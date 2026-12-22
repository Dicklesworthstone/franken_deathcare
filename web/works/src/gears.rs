//! Tooth shapes that mesh. The involute flanks, centre distances, contact ratios and backlash come
//! from FrankenSim's `fs-machine`; the root fillet is the trochoid the hob's rounded tip cuts.

use crate::Fault;
use engine::fs_machine::MachineFrameSpec;
use engine::fs_machine::gears::{
    InvoluteGearSpec, InvoluteMeshGeometry, InvolutePairSpec, analyze_involute_pair,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The hob's tip radius, in modules (ISO 53 profile A).
const HOB_TIP: f64 = 0.38;
const PRESSURE: f64 = 20.0 * PI / 180.0;

pub fn spur(id: &str, teeth: usize, module: f64, shift: f64, face: f64) -> InvoluteGearSpec {
    InvoluteGearSpec {
        id: id.to_owned(),
        frame: MachineFrameSpec::default(),
        teeth,
        module_m: module,
        pressure_angle_rad: PRESSURE,
        profile_shift: shift,
        addendum_coeff: 1.0,
        dedendum_coeff: 1.25,
        face_width_m: face,
        is_internal: false,
    }
}

fn involute(angle: f64) -> f64 {
    angle.tan() - angle
}

/// Half of one tooth, from the middle of the space before it to its tip, in polar form
/// `[radius, angle]`, for a tooth centred on angle 0. The space side has negative angles.
fn half_tooth(
    gear: &InvoluteGearSpec,
    thinning: f64,
    steps: usize,
) -> Result<Vec<[f64; 2]>, Fault> {
    let (m, r, a) = (
        gear.module_m,
        gear.pitch_radius_m(),
        gear.pressure_angle_rad,
    );
    let (rb, tip) = (gear.base_radius_m(), gear.tip_radius_m());
    let pitch_angle = TAU / gear.teeth as f64;
    // The hob: how deep it cuts below the pitch circle, and the centre of its rounded tip.
    let rho = HOB_TIP * m;
    let depth = m * (gear.dedendum_coeff - gear.profile_shift) - rho;
    let across =
        PI * m / 4.0 + thinning / 2.0 - (depth + gear.profile_shift * m) * a.tan() - rho / a.cos();
    if depth <= 0.0 || across <= 0.0 {
        return Err(Fault::new("the hob's tip does not fit in the tooth space"));
    }
    let mut points = Vec::with_capacity(2 * steps + 2);
    let root = r - depth - rho;
    // Angles are measured from the middle of the space here and shifted at the end.
    points.push([root, 0.0]);
    let last = depth / a.tan();
    for i in 0..=steps {
        let h = last * (i as f64 / steps as f64).powi(2);
        let reach = h.hypot(depth);
        let (x, y) = (h + rho * h / reach, r - depth - rho * depth / reach);
        let roll = (h - across) / r;
        points.push([x.hypot(y), x.atan2(y) - roll]);
    }
    let form = points.last().map_or(root, |p| p[0]);
    if form < rb {
        return Err(Fault::new("the hob undercuts this gear"));
    }
    // The flank: half the tooth's angle at the base circle, less the involute's own angle.
    let thickness = m * (FRAC_PI_2 + 2.0 * gear.profile_shift * a.tan()) - thinning;
    let half = thickness / (2.0 * r) + involute(a);
    let roll_at = |radius: f64| ((radius / rb).powi(2) - 1.0).max(0.0).sqrt();
    let (from, to) = (roll_at(form), roll_at(tip));
    for i in 1..=steps {
        let t = from + (to - from) * i as f64 / steps as f64;
        let ([x, y], _) = gear.involute_flank_point(t)?;
        points.push([x.hypot(y), pitch_angle / 2.0 - (half - y.atan2(x))]);
    }
    for p in &mut points {
        p[1] -= pitch_angle / 2.0;
    }
    Ok(points)
}

/// One tooth of a spur gear as `x, y` pairs, counter-clockwise, centred on the x axis, from the
/// middle of one space up to (not including) the middle of the next.
pub fn outline(gear: &InvoluteGearSpec, thinning: f64, steps: usize) -> Result<Vec<f64>, Fault> {
    let half = half_tooth(gear, thinning, steps)?;
    let up = half.iter().map(|p| [p[0], p[1]]);
    let down = half
        .iter()
        .rev()
        .take(half.len() - 1)
        .map(|p| [p[0], -p[1]]);
    Ok(up
        .chain(down)
        .flat_map(|[r, a]| [r * a.cos(), r * a.sin()])
        .collect())
}

/// Two gears in mesh, with the gears' shafts placed in a plane.
pub struct Mesh {
    pub pinion: InvoluteGearSpec,
    pub wheel: InvoluteGearSpec,
    pub thinning: f64,
    pub geometry: InvoluteMeshGeometry,
    /// Direction from the pinion's shaft to the wheel's.
    pub toward: f64,
}

impl Mesh {
    /// `thinning` is what each tooth gives up at the pitch circle, for backlash.
    pub fn new(
        pinion: InvoluteGearSpec,
        wheel: InvoluteGearSpec,
        thinning: f64,
        toward: f64,
    ) -> Result<Self, Fault> {
        let geometry = analyze_involute_pair(&InvolutePairSpec {
            pinion: pinion.clone(),
            wheel: wheel.clone(),
            center_distance_override_m: None,
            center_distance_tol_m: 0.0,
            tooth_thinning_m: 2.0 * thinning,
        })?;
        if geometry.transverse_contact_ratio <= 1.0
            || geometry.interference_margin_m <= 0.0
            || geometry.has_undercut()
        {
            return Err(Fault::new("these gears would not run"));
        }
        Ok(Self {
            pinion,
            wheel,
            thinning,
            geometry,
            toward,
        })
    }

    pub fn ratio(&self) -> f64 {
        self.wheel.teeth as f64 / self.pinion.teeth as f64
    }

    /// Where the wheel stands when the pinion stands at `angle`. Teeth are centred on angle 0 at
    /// rest. `side` is +1 when the wheel's load presses it counter-clockwise against the pinion's
    /// teeth, -1 when it presses the other way: the backlash is all on the unloaded flank.
    pub fn wheel_angle(&self, angle: f64, side: f64) -> f64 {
        let z = self.wheel.teeth as f64;
        let slack = self.geometry.transverse_backlash_m / 2.0 / self.wheel.pitch_radius_m();
        self.toward + PI + PI / z - (angle - self.toward) / self.ratio() + side * slack
    }

    /// The wheel shaft's position relative to the pinion's.
    #[cfg(test)]
    pub fn offset(&self) -> [f64; 2] {
        let a = self.geometry.working_center_distance_m;
        [a * self.toward.cos(), a * self.toward.sin()]
    }
}

/// One tooth of a bevel gear on the unit sphere as `x, y, z` triples: exact spherical involutes,
/// so two of them on axes that meet at the sphere's centre stay in contact as they turn. The gear's
/// axis is z and the tooth is centred over the x axis. Same order as [`outline`].
pub fn bevel_outline(
    teeth: usize,
    mate: usize,
    thinning: f64,
    steps: usize,
) -> Result<Vec<f64>, Fault> {
    if teeth < 12 || mate < 12 {
        return Err(Fault::new("a bevel gear here needs at least 12 teeth"));
    }
    let z = teeth as f64;
    let pitch = z.atan2(mate as f64);
    // Module on the unit sphere: the pitch circle there is sin(pitch) in radius.
    let m = 2.0 * pitch.sin() / z;
    let base = (PRESSURE.cos() * pitch.sin()).asin();
    let (tip, root) = (pitch + m, pitch - 1.2 * m);
    // The involute's roll and longitude at a cone angle.
    let roll = |cone: f64| (cone.cos() / base.cos()).clamp(-1.0, 1.0).acos() / base.sin();
    let longitude = |cone: f64| {
        let t = roll(cone);
        let s = t * base.sin();
        t - (s.sin()).atan2(s.cos() * base.sin())
    };
    let half = PI / (2.0 * z) - thinning / (2.0 * pitch.sin()) + longitude(pitch);
    let start = base.max(root);
    let mut side: Vec<[f64; 2]> = vec![[root, -PI / z]];
    // Below the base cone the flank runs straight down and turns into the root with a small radius.
    let foot = half - longitude(start);
    let round = (PI / z - foot).min(0.3 * m / root.sin()) * 0.98;
    for i in 0..=4 {
        let a = FRAC_PI_2 * f64::from(i) / 4.0;
        side.push([
            root + 0.3 * m * (1.0 - a.cos()),
            -(foot + round * (1.0 - a.sin())),
        ]);
    }
    for i in 0..=steps {
        let cone = start + (tip - start) * i as f64 / steps as f64;
        if cone > root + 0.3 * m {
            side.push([cone, -(half - longitude(cone))]);
        }
    }
    let down = side
        .iter()
        .rev()
        .take(side.len() - 1)
        .map(|p| [p[0], -p[1]]);
    Ok(side
        .iter()
        .copied()
        .chain(down)
        .flat_map(|[cone, a]| [cone.sin() * a.cos(), cone.sin() * a.sin(), cone.cos()])
        .collect())
}

/// One tooth of a roller-chain sprocket to ISO 606 (mean of its largest and smallest tooth forms),
/// in the same order as [`outline`]. `roller` is the chain roller's diameter.
pub fn sprocket_outline(
    teeth: usize,
    pitch: f64,
    roller: f64,
    steps: usize,
) -> Result<Vec<f64>, Fault> {
    if teeth < 9 || roller >= pitch || steps < 2 {
        return Err(Fault::new("not a roller-chain sprocket"));
    }
    let z = teeth as f64;
    let r = pitch / (2.0 * (PI / z).sin());
    let seat = 0.505 * roller + 0.0345 * (roller * 1000.0).cbrt() / 1000.0;
    let seat_angle = (130.0 - 90.0 / z).to_radians();
    let flank = 0.5 * (0.12 * roller * (z + 2.0) + 0.008 * roller * (z * z + 180.0));
    let tip = r + 0.25 * (2.25 * pitch - 1.6 * pitch / z - 2.0 * roller);
    // Built around the seat at [r, 0], then turned half a pitch so that a tooth is centred on x.
    let mut half: Vec<[f64; 2]> = Vec::new();
    for i in 0..=steps {
        let a = PI - seat_angle / 2.0 * i as f64 / steps as f64;
        half.push([r + seat * a.cos(), seat * a.sin()]);
    }
    let a = PI - seat_angle / 2.0;
    let centre = [r + (seat + flank) * a.cos(), (seat + flank) * a.sin()];
    let middle = PI / z;
    for i in 1..=200 {
        let b = a - PI + 0.004 * f64::from(i);
        let p = [centre[0] + flank * b.cos(), centre[1] + flank * b.sin()];
        if p[0].hypot(p[1]) >= tip || p[1].atan2(p[0]) >= middle * 0.985 {
            break;
        }
        if i % 6 == 0 {
            half.push(p);
        }
    }
    let polar: Vec<[f64; 2]> = half
        .iter()
        .map(|p| [p[0].hypot(p[1]), p[1].atan2(p[0]) - middle])
        .collect();
    let down = polar
        .iter()
        .rev()
        .take(polar.len() - 1)
        .map(|p| [p[0], -p[1]]);
    Ok(polar
        .iter()
        .copied()
        .chain(down)
        .flat_map(|[r, a]| [r * a.cos(), r * a.sin()])
        .collect())
}
