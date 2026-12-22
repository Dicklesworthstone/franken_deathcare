use crate::cooler::Cooler;
use crate::gears::{Mesh, bevel_outline, outline, sprocket_outline, spur};
use crate::hoist::Hoist;
use crate::lowering::Lowering;
use crate::van::Van;
use crate::wind::{SPECIES, Wind};
use crate::{Fault, Machine};
use std::f64::consts::{PI, TAU};

type Outcome = Result<(), Fault>;

/// A whole gear as a closed polygon, turned by `angle` and moved to `at`.
fn whole(tooth: &[f64], teeth: usize, angle: f64, at: [f64; 2]) -> Vec<[f64; 2]> {
    (0..teeth)
        .flat_map(|i| {
            let (s, c) = (angle + TAU * i as f64 / teeth as f64).sin_cos();
            tooth
                .as_chunks::<2>()
                .0
                .iter()
                .map(move |p| [at[0] + p[0] * c - p[1] * s, at[1] + p[0] * s + p[1] * c])
        })
        .collect()
}

/// How far a point is inside a polygon; negative outside.
fn depth(p: [f64; 2], polygon: &[[f64; 2]]) -> f64 {
    let (mut inside, mut near) = (false, f64::INFINITY);
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        near = near.min((p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy));
    }
    if inside { near } else { -near }
}

/// The deepest one gear's outline reaches into the other's, near the point of mesh.
fn overlap(mesh: &Mesh, angle: f64, wheel_angle: f64) -> Result<f64, Fault> {
    let steps = 40;
    let a = whole(
        &outline(&mesh.pinion, mesh.thinning, steps)?,
        mesh.pinion.teeth,
        angle,
        [0.0, 0.0],
    );
    let b = whole(
        &outline(&mesh.wheel, mesh.thinning, steps)?,
        mesh.wheel.teeth,
        wheel_angle,
        mesh.offset(),
    );
    let r = mesh.pinion.pitch_radius_m();
    let pitch = [r * mesh.toward.cos(), r * mesh.toward.sin()];
    let near =
        |p: &&[f64; 2]| (p[0] - pitch[0]).hypot(p[1] - pitch[1]) < 5.0 * mesh.pinion.module_m;
    let (na, nb): (Vec<_>, Vec<_>) = (
        a.iter().filter(near).copied().collect(),
        b.iter().filter(near).copied().collect(),
    );
    let ab = na
        .iter()
        .map(|p| depth(*p, &b))
        .fold(f64::NEG_INFINITY, f64::max);
    let ba = nb
        .iter()
        .map(|p| depth(*p, &a))
        .fold(f64::NEG_INFINITY, f64::max);
    Ok(ab.max(ba))
}

#[test]
fn a_tooth_outline_is_one_smooth_closed_shape() -> Outcome {
    for (teeth, module, shift) in [
        (18, 0.004, 0.0),
        (72, 0.004, 0.0),
        (90, 0.0015, 0.0),
        (22, 0.002, 0.2),
    ] {
        let gear = spur("tested", teeth, module, shift, 0.02);
        let tooth = outline(&gear, 4.0e-5, 24)?;
        let points = tooth.as_chunks::<2>().0;
        // Fillet and flank meet at one point with one tangent: no step and no corner.
        let radius = |p: &[f64; 2]| p[0].hypot(p[1]);
        let tip = points.iter().map(radius).fold(0.0, f64::max);
        let root = points.iter().map(radius).fold(f64::INFINITY, f64::min);
        assert!(
            (tip - gear.tip_radius_m()).abs() < 1e-9 && (root - gear.root_radius_m()).abs() < 1e-9
        );
        for w in points[1..points.len() / 2 - 1].windows(3) {
            let (u, v) = (
                [w[1][0] - w[0][0], w[1][1] - w[0][1]],
                [w[2][0] - w[1][0], w[2][1] - w[1][1]],
            );
            let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
            assert!(
                turn.abs() < 0.3,
                "a corner of {turn} rad in a {teeth}-tooth gear"
            );
        }
        for w in points.windows(2) {
            assert!(
                w[0][1].atan2(w[0][0]) < w[1][1].atan2(w[1][0]) + 1e-12,
                "the outline doubles back"
            );
        }
    }
    Ok(())
}

#[test]
fn gears_touch_on_the_loaded_flank_and_never_overlap() -> Outcome {
    let (hoist, lowering) = (Hoist::new()?, Lowering::new()?);
    let sides = [-1.0, 1.0, -1.0, 1.0, -1.0, 1.0];
    for (mesh, side) in hoist.train.iter().chain(&lowering.train).zip(sides) {
        assert!(mesh.geometry.transverse_contact_ratio > 1.5);
        for i in 0..23 {
            let angle = TAU / mesh.pinion.teeth as f64 * f64::from(i) / 23.0 + 0.3;
            let at = mesh.wheel_angle(angle, side);
            let touching = overlap(mesh, angle, at)?;
            // Two micrometres is what 40 straight segments to a flank cost.
            assert!(
                touching.abs() < 2.0e-6,
                "{} at {angle}: {touching}",
                mesh.pinion.id
            );
            // Turned a little further the way the load pushes, the teeth would run into each other;
            // turned back, they come clear.
            let nudge = 2.0e-5 / mesh.wheel.pitch_radius_m();
            assert!(overlap(mesh, angle, at + side * nudge)? > 1.0e-5);
            assert!(overlap(mesh, angle, at - side * nudge)? < -1.0e-5);
        }
    }
    Ok(())
}

#[test]
fn bevel_teeth_mesh_on_crossed_shafts() -> Outcome {
    // Mitre gears: axes z and x, meeting at the origin. Points of one tooth flank must stay outside
    // the other gear's teeth. In the gear's own frame, compare longitude at the same cone angle.
    let (z, thin) = (20_usize, 0.004);
    let tooth = bevel_outline(z, z, thin, 24)?;
    let half: Vec<[f64; 2]> = tooth
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| [p[2].clamp(-1.0, 1.0).acos(), p[1].atan2(p[0])])
        .collect();
    let flank: Vec<[f64; 2]> = half.iter().copied().filter(|p| p[1] > 0.0).collect();
    let limit = |cone: f64| {
        flank
            .windows(2)
            .find(|w| (w[0][0] - cone) * (w[1][0] - cone) <= 0.0)
            .map(|w| {
                let t = if (w[1][0] - w[0][0]).abs() < 1e-12 {
                    0.0
                } else {
                    (cone - w[0][0]) / (w[1][0] - w[0][0])
                };
                w[0][1] + t * (w[1][1] - w[0][1])
            })
    };
    let mut closest = f64::INFINITY;
    for i in 0..60 {
        let turn = TAU / z as f64 * f64::from(i) / 60.0;
        for tooth_number in -2..=2 {
            for p in tooth.as_chunks::<3>().0 {
                // First gear about +z, meshing toward +x; second about +x, meshing toward +z.
                let a = turn + TAU / z as f64 * f64::from(tooth_number);
                let (s, c) = a.sin_cos();
                let q = [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]];
                // Into the second gear's frame: its axis is x and its teeth are centred over z.
                let b = turn + PI / z as f64;
                let (cone, mut lon) = (q[0].clamp(-1.0, 1.0).acos(), q[1].atan2(q[2]) - b);
                let pitch = TAU / z as f64;
                lon -= (lon / pitch).round() * pitch;
                if let Some(edge) = limit(cone) {
                    closest = closest.min((lon.abs() - edge) * cone.sin());
                }
            }
        }
    }
    // A clearance of about half the backlash everywhere, and nothing inside.
    assert!(closest > -2.0e-5 && closest < thin, "closest {closest}");
    Ok(())
}

#[test]
fn a_roller_sits_in_the_sprocket() -> Outcome {
    let (teeth, pitch, roller) = (17_usize, 0.019_05, 0.011_91);
    let gear = whole(
        &sprocket_outline(teeth, pitch, roller, 12)?,
        teeth,
        0.0,
        [0.0, 0.0],
    );
    let r = pitch / (2.0 * (PI / teeth as f64).sin());
    for i in 0..teeth {
        let a = (i as f64 + 0.5) * TAU / teeth as f64;
        let clear = -depth([r * a.cos(), r * a.sin()], &gear) - roller / 2.0;
        assert!(clear > 0.0 && clear < 1.5e-4, "roller clearance {clear}");
    }
    Ok(())
}

fn field<M: Machine>(machine: &M, name: &str) -> f64 {
    let mut out = Vec::new();
    machine.read(&mut out);
    assert_eq!(out.len(), M::FIELDS.len());
    M::FIELDS
        .iter()
        .position(|f| *f == name)
        .map_or(f64::NAN, |i| out[i])
}

#[test]
fn the_door_opens_only_for_a_signature() -> Outcome {
    let mut hoist = Hoist::new()?;
    hoist.act("want", 1.0)?;
    for _ in 0..240 {
        hoist.advance(1.0 / 60.0)?;
    }
    assert!(
        field(&hoist, "door").abs() < 1e-9
            && field(&hoist, "bolt") == 0.0
            && field(&hoist, "motorRpm") == 0.0
    );

    hoist.act("sign", 1.0)?;
    hoist.act("want", 1.0)?;
    let (mut seconds, mut fastest, mut early) = (0.0, 0.0_f64, true);
    while field(&hoist, "stage") as u8 != 3 && seconds < 30.0 {
        hoist.advance(1.0 / 60.0)?;
        seconds += 1.0 / 60.0;
        // The door never moves before the bolt is out.
        early &= field(&hoist, "door") < 1e-9 || field(&hoist, "bolt") > 0.03;
        fastest = fastest.max(field(&hoist, "speed"));
        assert!(field(&hoist, "motorRpm") < 1900.0);
    }
    assert!(early, "the door moved against the bolt");
    assert!((8.0..16.0).contains(&seconds), "opened in {seconds} s");
    assert!((0.09..0.115).contains(&fastest), "{fastest} m/s");
    let travel = hoist
        .spec()?
        .iter()
        .find(|(n, _)| *n == "travel")
        .map_or(0.0, |(_, v)| *v);
    assert!((field(&hoist, "door") - travel).abs() < 2e-3);

    // With the motor off, the brake takes hold and keeps the door where it is.
    for _ in 0..30 {
        hoist.advance(1.0 / 60.0)?;
    }
    let held = field(&hoist, "door");
    assert!((held - travel).abs() < 2e-3 && field(&hoist, "speed") == 0.0);
    for _ in 0..300 {
        hoist.advance(1.0 / 60.0)?;
    }
    assert!((field(&hoist, "door") - held).abs() < 1e-6);
    // The hot face cools while it can see the room.
    assert!(
        field(&hoist, "hotFace") < 1140.0 && field(&hoist, "hotFace") > 700.0,
        "{}",
        field(&hoist, "hotFace")
    );

    hoist.act("want", 0.0)?;
    for _ in 0..1200 {
        hoist.advance(1.0 / 60.0)?;
    }
    assert!(field(&hoist, "door").abs() < 2e-3 && field(&hoist, "bolt") < 1e-3);
    // The signature is spent.
    assert!(field(&hoist, "signed") == 0.0);
    hoist.act("want", 1.0)?;
    for _ in 0..240 {
        hoist.advance(1.0 / 60.0)?;
    }
    assert!(field(&hoist, "door").abs() < 2e-3);
    Ok(())
}

#[test]
fn a_signature_taken_back_stops_the_door() -> Outcome {
    // While the bolt is drawing, and again with the door on its way up.
    for seconds in [0.02, 4.0] {
        let mut hoist = Hoist::new()?;
        hoist.act("sign", 1.0)?;
        hoist.act("want", 1.0)?;
        hoist.advance(0.02)?;
        for _ in 0..(seconds * 60.0) as usize {
            hoist.advance(1.0 / 60.0)?;
        }
        let up = field(&hoist, "door");
        assert!((up > 0.1) == (seconds > 1.0), "{up} m after {seconds} s");
        hoist.act("sign", 0.0)?;
        for _ in 0..1200 {
            hoist.advance(1.0 / 60.0)?;
        }
        assert!(field(&hoist, "stage") == 0.0 && field(&hoist, "door").abs() < 2e-3);
        assert!(field(&hoist, "bolt") < 1e-3);
    }
    Ok(())
}

#[test]
fn a_second_signature_given_while_the_bolt_shoots_opens_the_door_again() -> Outcome {
    let mut hoist = Hoist::new()?;
    let until = |hoist: &mut Hoist, stage: f64| -> Outcome {
        for _ in 0..60 * 60 * 10 {
            if field(hoist, "stage") == stage {
                return Ok(());
            }
            hoist.advance(1.0 / 600.0)?;
        }
        Err(Fault(format!("never reached stage {stage}")))
    };
    hoist.act("sign", 1.0)?;
    hoist.act("want", 1.0)?;
    until(&mut hoist, 3.0)?;
    hoist.act("want", 0.0)?;
    until(&mut hoist, 5.0)?;
    // The first signature is spent, so asking again is refused.
    hoist.act("want", 1.0)?;
    assert!(field(&hoist, "refused") > 0.0 && field(&hoist, "signed") == 0.0);
    hoist.act("sign", 1.0)?;
    hoist.act("want", 1.0)?;
    until(&mut hoist, 3.0)
}

#[test]
fn the_door_picks_up_speed_alike_both_ways() -> Outcome {
    let mut hoist = Hoist::new()?;
    hoist.act("sign", 1.0)?;
    hoist.act("want", 1.0)?;
    let reach = |hoist: &mut Hoist, stage: u8| -> Result<f64, Fault> {
        while field(hoist, "stage") as u8 != stage {
            hoist.advance(1.0 / 120.0)?;
        }
        let mut seconds = 0.0;
        while field(hoist, "motorRpm").abs() < 1500.0 && seconds < 5.0 {
            hoist.advance(1.0 / 120.0)?;
            seconds += 1.0 / 120.0;
        }
        Ok(seconds)
    };
    let up = reach(&mut hoist, 2)?;
    while field(&hoist, "stage") as u8 != 3 {
        hoist.advance(1.0 / 60.0)?;
    }
    hoist.act("want", 0.0)?;
    let down = reach(&mut hoist, 4)?;
    assert!(
        (0.7..1.3).contains(&up) && (up - down).abs() < 0.15,
        "{up} s up, {down} s down"
    );
    Ok(())
}

#[test]
fn trees_sway_at_the_pace_of_real_trees() -> Outcome {
    for (kind, s) in SPECIES.iter().enumerate().take(7) {
        let [first, second, limb] = Wind::hertz(kind, 14.0)?;
        assert!((0.12..0.9).contains(&first), "{}: {first} Hz", s.name);
        assert!(
            second > 2.0 * first && limb >= first,
            "{}: {second} and {limb} Hz",
            s.name
        );
        // Taller trees of the same form are slower.
        assert!(Wind::hertz(kind, 24.0)?[0] < first);
    }
    // Moore and Maguire's fit to 602 measured conifers (Trees 18, 2004): the frequency goes with the
    // trunk's diameter at breast height, in centimetres, over the square of the height.
    for (kind, s) in SPECIES.iter().enumerate().take(6).skip(3) {
        for height in [14.0, 24.0] {
            let measured = 0.0948 + 3.4317 * 100.0 * s.slender / height;
            let ours = Wind::hertz(kind, height)?[0];
            assert!(
                (ours / measured - 1.0).abs() < 0.2,
                "{} at {height} m: {ours} Hz, measured {measured}",
                s.name
            );
        }
    }
    Ok(())
}

#[test]
fn a_breeze_moves_trees_a_little_and_differently() -> Outcome {
    let trees = [
        0.0, 16.0, 0.0, 0.0, 0.0, 16.0, 60.0, 10.0, 3.0, 18.0, 5.0, -40.0,
    ];
    let mut wind = Wind::new(&trees, 4.0, 7)?;
    let (mut most, mut apart, mut out) = (0.0_f64, 0.0_f64, Vec::new());
    for _ in 0..1800 {
        wind.advance(1.0 / 60.0)?;
        out.clear();
        wind.read(&mut out);
        most = most.max(out[0].abs());
        apart = apart.max((out[0] - out[4]).abs());
    }
    assert!((0.002..0.5).contains(&most), "swayed {most} m");
    assert!(apart > 0.1 * most, "two trees 60 m apart moved together");
    Ok(())
}

#[test]
fn a_casket_goes_down_at_a_steady_pace_and_stops_when_told() -> Outcome {
    let mut device = Lowering::new()?;
    let run = |device: &mut Lowering, seconds: f64| -> Outcome {
        for _ in 0..(seconds * 60.0) as usize {
            device.advance(1.0 / 60.0)?;
        }
        Ok(())
    };
    // The brake holds it.
    let top = field(&device, "drop");
    // Six strap ends share its weight, each pulling along its own slope.
    let upright = field(&device, "tension") * field(&device, "strapAngle").cos();
    assert!((6.0 * upright - 205.0 * 9.806_65).abs() < 1e-6);
    run(&mut device, 5.0)?;
    assert!((field(&device, "drop") - top).abs() < 1e-6);

    device.act("hold", 0.0)?;
    run(&mut device, 9.0)?;
    let middle = field(&device, "speed");
    assert!((0.04..0.11).contains(&middle), "{middle} m/s");
    assert!(
        (500.0..1500.0).contains(&field(&device, "governorRpm")) && field(&device, "shoe") == 1.0
    );
    // The governor turns the lost height into heat: weight times speed, less what the gears lose.
    let share = field(&device, "heat") / (205.0 * 9.806_65 * middle);
    assert!((0.8..0.92).contains(&share), "{share} of the power");

    device.act("hold", 1.0)?;
    run(&mut device, 3.0)?;
    let held = field(&device, "drop");
    assert!(
        field(&device, "speed") == 0.0 && held > 0.3 && held < 1.4,
        "stopped at {held}"
    );
    device.act("hold", 0.0)?;
    run(&mut device, 30.0)?;
    assert!((field(&device, "drop") - 1.46).abs() < 1e-9 && field(&device, "governorRpm") == 0.0);
    // The ground has the casket now.
    assert!(
        field(&device, "tension") < 1e-6,
        "{} N",
        field(&device, "tension")
    );
    // The rollers have given out exactly the webbing that hangs there.
    let mut turned = 0.0;
    let (steps, paid) = (20_000, field(&device, "paid"));
    for i in 0..steps {
        let out = paid * (f64::from(i) + 0.5) / f64::from(steps);
        turned += paid / f64::from(steps) / (0.0215_f64.powi(2) + 0.0016 * (2.6 - out) / PI).sqrt();
    }
    assert!((turned - field(&device, "roller")).abs() < 1e-3, "{turned}");

    device.act("raise", 1.0)?;
    run(&mut device, 60.0)?;
    assert!(
        (field(&device, "drop") - top).abs() < 1e-9,
        "wound back to {}",
        field(&device, "drop")
    );
    Ok(())
}

#[test]
fn a_tray_reaches_its_bay_and_the_refrigerator_stays_cold() -> Outcome {
    let mut cooler = Cooler::new(2)?;
    cooler.act("fill", 2.0)?;
    for _ in 0..600 {
        cooler.advance(1.0 / 60.0)?;
    }
    assert!(
        (field(&cooler, "height") - 0.42).abs() < 0.005,
        "the deck drifted to {}",
        field(&cooler, "height")
    );
    cooler.act("stow", 5.0)?;
    let (mut seconds, mut highest, mut strongest) = (0.0, 0.0_f64, 0.0_f64);
    while field(&cooler, "full5") < 0.5 && seconds < 90.0 {
        cooler.advance(1.0 / 60.0)?;
        seconds += 1.0 / 60.0;
        highest = highest.max(field(&cooler, "height"));
        strongest = strongest.max(field(&cooler, "pressure"));
        // The tray never moves against a shut door.
        assert!(field(&cooler, "tray") < 1e-6 || field(&cooler, "door5") > 1.8);
        // Nor does a door swing while the lift stands in its way, and the tray rolls only when docked.
        let (door, across) = (field(&cooler, "door5"), field(&cooler, "across"));
        assert!(
            door == 0.0 || door > 1.85 || across == -0.5,
            "door {door}, lift {across}"
        );
        // Once in its bay it stays there while the lift moves off.
        let stowed = field(&cooler, "tray") == 1.0 && field(&cooler, "full5") == 1.0;
        assert!(field(&cooler, "tray") == 0.0 || across == 0.5 || stowed);
    }
    assert!((10.0..60.0).contains(&seconds), "stowed in {seconds} s");
    assert!((highest - 1.50).abs() < 0.012, "rose to {highest}");
    assert!((6.0e6..18.0e6).contains(&strongest), "{strongest} Pa");
    for _ in 0..60 * 60 * 12 {
        cooler.advance(1.0 / 60.0)?;
        assert!(
            (-1.0..9.0).contains(&field(&cooler, "air")),
            "{} C",
            field(&cooler, "air")
        );
    }
    assert!((1.5..4.6).contains(&field(&cooler, "air")));
    assert!(field(&cooler, "door5") == 0.0 && (field(&cooler, "height") - 0.42).abs() < 0.005);
    cooler.act("fetch", 5.0)?;
    for _ in 0..60 * 60 {
        cooler.advance(1.0 / 60.0)?;
    }
    assert!(
        field(&cooler, "full5") == 0.0
            && field(&cooler, "tray") == 0.0
            && field(&cooler, "carrying") == 1.0
    );
    assert!(cooler.act("stow", 9.0).is_err());
    // One tray to a bay, counting the work already asked for.
    assert!(cooler.act("stow", 0.0).is_err() && cooler.act("fetch", 4.0).is_err());
    cooler.act("stow", 4.0)?;
    assert!(cooler.act("stow", 4.0).is_err());
    cooler.act("fetch", 4.0)?;
    // And nothing is set down on a deck that is at work.
    assert!(cooler.act("load", 1.0).is_err());
    cooler.act("fill", 4.0)?;
    cooler.act("load", 1.0)?;
    cooler.advance(1.0 / 60.0)?;
    assert!(field(&cooler, "carrying") == 1.0 && field(&cooler, "tray") == 0.0);
    Ok(())
}

/// Runs until the lift is done, following the deck: its top speed, and the oil's least and greatest
/// pressure.
fn watch(cooler: &mut Cooler) -> Result<(f64, f64, f64), Fault> {
    let (mut seconds, mut fastest, mut least, mut most) = (0.0, 0.0_f64, f64::MAX, 0.0_f64);
    let mut before = field(cooler, "height");
    while field(cooler, "bay") >= 0.0 || field(cooler, "waiting") > 0.0 {
        cooler.advance(1.0 / 60.0)?;
        seconds += 1.0 / 60.0;
        let (now, pressure) = (field(cooler, "height"), field(cooler, "pressure"));
        fastest = fastest.max((now - before).abs() * 60.0);
        (least, most) = (least.min(pressure), most.max(pressure));
        before = now;
        assert!(seconds < 90.0, "still at it at a height of {now}");
    }
    Ok((fastest, least, most))
}

#[test]
fn the_lift_serves_every_bay_without_a_bounce() -> Outcome {
    for columns in [1, 2] {
        let mut cooler = Cooler::new(columns)?;
        for bay in 0..3 * columns {
            for input in ["stow", "fetch"] {
                cooler.act(input, bay as f64)?;
                cooler.advance(1.0 / 60.0)?;
                let (fastest, least, most) = watch(&mut cooler)?;
                assert!(fastest < 0.16, "{input} {bay}: {fastest} m/s");
                // The oil carries the deck throughout, and the relief valve stays shut.
                assert!(
                    least > 3.0e5 && most < 1.5e7,
                    "{input} {bay}: {least} to {most} Pa"
                );
            }
            // The job ends 4 mm above the stop. The deck closes in on it, brings the tray down and
            // then stands still under it.
            let near = field(&cooler, "height");
            for _ in 0..60 {
                cooler.advance(1.0 / 60.0)?;
            }
            let height = field(&cooler, "height");
            assert!(
                (0.0..0.004).contains(&(near - height)),
                "{near} and then {height}"
            );
            for _ in 0..300 {
                cooler.advance(1.0 / 60.0)?;
            }
            assert!(
                field(&cooler, "carrying") == 1.0 && field(&cooler, "height") == height,
                "{height} and then {}",
                field(&cooler, "height")
            );
        }
    }
    Ok(())
}

#[test]
fn the_van_keeps_its_lane_rolls_without_slipping_and_stops_at_the_door() -> Outcome {
    let mut van = Van::new()?;
    assert!(van.course(&[0.0, 0.0]).is_err());
    van.course(&[0.0, 0.0, 0.0, 80.0, 60.0, 80.0, 60.0, 20.0])?;
    van.act("go", 1.0)?;
    let (mut seconds, mut fastest, mut lean, mut dip) = (0.0, 0.0_f64, 0.0_f64, 0.0_f64);
    let mut before = [field(&van, "x"), field(&van, "z")];
    let length = field(&van, "left");
    let mut turned = [field(&van, "spin2"), field(&van, "spin3")];
    let mut rolled = [0.0; 2];
    let (mut wheel, mut wound) = (0.0, 0.0_f64);
    while field(&van, "going") > 0.5 && seconds < 90.0 {
        van.advance(1.0 / 60.0)?;
        seconds += 1.0 / 60.0;
        let now = [field(&van, "x"), field(&van, "z")];
        let moved = (now[0] - before[0]).hypot(now[1] - before[1]);
        assert!(moved < 0.35, "jumped {moved} m in a frame");
        before = now;
        for (side, name) in ["spin2", "spin3"].into_iter().enumerate() {
            let spin = field(&van, name);
            rolled[side] += (spin - turned[side]) * 0.352;
            turned[side] = spin;
        }
        fastest = fastest.max(field(&van, "speed"));
        lean = lean.max(field(&van, "roll").abs());
        dip = dip.max(field(&van, "pitch").abs());
        // The inner front wheel always turns further than the outer one.
        let (l, r) = (field(&van, "steerLeft"), field(&van, "steerRight"));
        assert!(if l + r > 0.0 { l >= r } else { l <= r }, "{l} {r}");
        assert!(l.abs().max(r.abs()) < 0.55, "steered {l} and {r}");
        wound = wound.max(((l + r) / 2.0 - wheel).abs() * 60.0);
        wheel = (l + r) / 2.0;
    }
    assert!((15.0..45.0).contains(&seconds), "took {seconds} s");
    assert!((8.0..13.5).contains(&fastest), "{fastest} m/s");
    assert!(
        (0.1..0.7).contains(&wound),
        "the front wheels turned at {wound} rad/s"
    );
    assert!(
        (0.008..0.07).contains(&lean) && (0.003..0.05).contains(&dip),
        "roll {lean}, pitch {dip}"
    );
    assert!(
        (field(&van, "x") - 60.0).abs() < 0.1 && (field(&van, "z") - (20.0 - 1.515)).abs() < 0.15
    );
    // Two left turns. Between them the rear wheels roll the length of the lane, and the outer one
    // rolls further than the inner by the track times the angle turned.
    let turn = field(&van, "heading");
    let [inner, outer] = rolled;
    assert!((turn - PI).abs() < 0.02, "turned {turn}");
    assert!(
        ((inner + outer) / 2.0 - length).abs() < 0.05 && (outer - inner - 1.61 * turn).abs() < 0.05,
        "rolled {inner} and {outer} over {length}"
    );
    Ok(())
}

#[test]
fn a_van_takes_a_cramped_corner_slowly_and_refuses_one_it_cannot_steer() -> Outcome {
    // A half turn from one lane into another, 12 m apart, and then one of 9 m.
    let mut van = Van::new()?;
    van.course(&[0.0, 0.0, 30.0, 0.0, 30.0, 12.0, 0.0, 12.0])?;
    van.act("go", 1.0)?;
    let (mut most, mut slowest, mut far) = (0.0_f64, 9.0_f64, 0.0_f64);
    while field(&van, "going") > 0.5 {
        van.advance(1.0 / 60.0)?;
        let wheel = field(&van, "steerLeft")
            .abs()
            .max(field(&van, "steerRight").abs());
        most = most.max(wheel);
        far = far.max(field(&van, "x"));
        if wheel > 0.4 {
            slowest = slowest.min(field(&van, "speed"));
        }
    }
    // No minivan turns its inner front wheel much past 40 degrees.
    assert!((0.55..0.70).contains(&most), "steered {most}");
    assert!((1.0..3.6).contains(&slowest), "{slowest} m/s");
    assert!(far < 32.0, "swung out to {far}");
    assert!((field(&van, "z") - 12.0).abs() < 1e-3 && (field(&van, "x") + 1.515).abs() < 0.15);
    for lane in [
        &[0.0, 0.0, 30.0, 0.0, 30.0, 9.0, 0.0, 9.0][..],
        &[0.0, 0.0, 30.0, 0.0, 0.0, 0.0],
        &[0.0, 0.0, f64::NAN, 0.0],
        &[0.0, 0.0, 0.0, 0.0],
    ] {
        assert!(van.course(lane).is_err());
    }
    // A refused lane leaves the van where it was.
    assert!((field(&van, "z") - 12.0).abs() < 1e-3);
    Ok(())
}

#[test]
fn a_single_column_serves_three_bays() -> Outcome {
    let mut cooler = Cooler::new(1)?;
    cooler.act("stow", 2.0)?;
    let mut seconds = 0.0;
    while field(&cooler, "full2") < 0.5 && seconds < 90.0 {
        cooler.advance(1.0 / 60.0)?;
        seconds += 1.0 / 60.0;
        let (door, across) = (field(&cooler, "door2"), field(&cooler, "across"));
        assert!(door == 0.0 || door > 1.85 || across == -0.5);
    }
    assert!(seconds < 60.0 && (field(&cooler, "height") - 1.50).abs() < 0.012);
    assert!(cooler.act("stow", 3.0).is_err());
    Ok(())
}
