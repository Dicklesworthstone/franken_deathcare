//! The device that lowers a casket into a grave. The straps are wound on two long rollers, geared
//! together at the corners of the frame. The casket's own weight turns the rollers; a train of
//! gears steps the slow turn up to a small governor whose shoes swing out against a drum, so the
//! casket goes down at a steady walk-behind pace whatever it weighs. A hand brake stops it anywhere.
//!
//! Sizes follow the common steel device: 34 by 92 in clear inside, 20 ft straps of 2 in webbing,
//! 1,000 lb rated load.

use crate::axis::{Along, Axis, GRAVITY};
use crate::gears::{Mesh, spur};
use crate::{Fault, Machine};
use engine::fs_machine::elements::{ClutchBrakeSpec, evaluate_clutch_brake};
use engine::fs_machine::{FailureModeCard, FailureModeValidityEnvelope, MachineFrameSpec};
use std::f64::consts::{PI, TAU};

const INSIDE: [f64; 2] = [2.34, 0.86];
/// Roller tube radius, webbing thickness, and length of webbing on each roller at the start.
const CORE: f64 = 0.0215;
const WEB: f64 = 0.0016;
const WOUND: f64 = 2.6;
const STRAPS: f64 = 3.0;
/// Level distance from where the strap leaves the roller to the casket's lower edge.
const ASIDE: f64 = 0.105;
/// Depth of that edge below the rollers at the start and at the bottom.
const TOP: f64 = 0.055;
const BOTTOM: f64 = 1.46;
const CASKET: f64 = 205.0;
/// Share of the power that each gear pair passes on, and drag of the plain bearings.
const PAIR: f64 = 0.965;
const BEARINGS: f64 = 0.012;

/// The governor: four shoes of `SHOE` kg at `SWING` m, held in by light springs.
const SHOES: f64 = 4.0;
const SHOE: f64 = 0.12;
const SWING: f64 = 0.030;
const PRELOAD: f64 = 1.5;
/// Spring force added while a shoe crosses the gap to the drum.
const GAP_FORCE: f64 = 2.5;
const SPINNING: f64 = 5.4e-4;
/// The hand brake's largest clamp, and what a person at the crank can keep up.
const SQUEEZE: f64 = 170.0;
const CRANK: f64 = 115.0;

pub struct Lowering {
    pub train: [Mesh; 3],
    casket: Axis,
    /// Braking torque for each newton of clamp, from the brake element.
    drum: f64,
    disc: f64,
    hold: f64,
    ask_hold: f64,
    raise: bool,
    push: f64,
    drag: f64,
}

fn lining(id: &str, inner: f64, outer: f64, faces: usize) -> Result<f64, Fault> {
    let spec = ClutchBrakeSpec {
        id: id.to_owned(),
        frame: MachineFrameSpec::default(),
        friction_faces: faces,
        inner_radius_m: inner,
        outer_radius_m: outer,
        friction_coeff: 0.35,
        thermal_mass_j_per_k: 180.0,
        friction_card: FailureModeCard {
            card_id: "governor-organic-lining".to_owned(),
            mode_name: "dry_friction".to_owned(),
            citation: "Shigley, Mechanical Engineering Design, table 16-3: moulded lining on steel, 0.25 to 0.45".to_owned(),
            validity: FailureModeValidityEnvelope { temp_k_range: (230.0, 500.0), speed_rpm_range: (0.0, 5000.0), load_n_range: (0.0, 2000.0) },
            primary_limit: 0.35,
            empirical_only: true,
        },
    };
    Ok(evaluate_clutch_brake(&spec, 100.0, 90.0, SPINNING, 295.0)?.torque_uniform_wear_nm / 100.0)
}

impl Lowering {
    pub fn new() -> Result<Self, Fault> {
        let thin = 5.0e-5;
        Ok(Self {
            train: [
                Mesh::new(
                    spur("first pinion", 18, 0.002, 0.0, 0.016),
                    spur("first wheel", 60, 0.002, 0.0, 0.014),
                    thin,
                    62.0_f64.to_radians(),
                )?,
                Mesh::new(
                    spur("second pinion", 18, 0.0015, 0.0, 0.013),
                    spur("second wheel", 64, 0.0015, 0.0, 0.011),
                    thin,
                    158.0_f64.to_radians(),
                )?,
                Mesh::new(
                    spur("governor pinion", 18, 0.00125, 0.0, 0.011),
                    spur("third wheel", 68, 0.00125, 0.0, 0.009),
                    thin,
                    (-160.0_f64).to_radians(),
                )?,
            ],
            casket: {
                let mut a = Axis::new("casket", &Along::Slide, CASKET, 40.0)?;
                a.at = -TOP;
                a
            },
            drum: lining("governor drum", 0.036, 0.040, 1)?,
            disc: lining("hand brake", 0.034, 0.046, 2)?,
            hold: 1.0,
            ask_hold: 1.0,
            raise: false,
            push: 0.0,
            drag: 0.0,
        })
    }

    fn step_up(&self) -> f64 {
        self.train.iter().map(Mesh::ratio).product()
    }

    /// Webbing each roller has paid out when the casket's edge is `drop` below it.
    fn paid(drop: f64) -> f64 {
        ASIDE.hypot(drop) - ASIDE.hypot(TOP)
    }

    /// Radius of the webbing left on a roller.
    fn radius(paid: f64) -> f64 {
        (CORE * CORE + WEB * (WOUND - paid) / PI).sqrt()
    }

    /// The roller's angle, paying out positive. The wound webbing is an Archimedean spiral.
    fn turned(drop: f64) -> f64 {
        TAU * (Self::radius(0.0) - Self::radius(Self::paid(drop))) / WEB
    }

    /// Radians the rollers turn for each metre the casket goes down.
    fn rate(drop: f64) -> f64 {
        drop / ASIDE.hypot(drop) / Self::radius(Self::paid(drop))
    }

    fn shoes(&self, spin: f64) -> (f64, f64) {
        let swing = SHOE * SWING * spin * spin - PRELOAD;
        (
            (swing / GAP_FORCE).clamp(0.0, 1.0),
            SHOES * (swing - GAP_FORCE).max(0.0),
        )
    }

    fn substep(&mut self, dt: f64) -> Result<(), Fault> {
        // A hand takes a moment to move the lever or lean on the crank.
        self.hold += (self.ask_hold - self.hold) * dt / 0.3;
        let drop = -self.casket.at;
        let gearing = Self::rate(drop) * self.step_up();
        let spin = self.casket.speed * gearing;
        let weight = CASKET * GRAVITY;
        let ask = if self.raise {
            (CRANK / self.casket.speed.max(0.02)).min(1.3 * weight)
        } else {
            0.0
        };
        self.push += (ask - self.push) * dt / 0.45;
        let clamp = SQUEEZE * (self.hold - 0.02).max(0.0);
        let torque = self.drum * self.shoes(spin).1 + self.disc * clamp;
        self.drag = torque * spin.abs();
        // Losses in the gears help to hold a falling load.
        let grip = torque * gearing / PAIR.powi(4) + BEARINGS * weight;
        self.casket
            .advance(self.push, grip, SPINNING * gearing * gearing, dt)?;
        let at = self.casket.at.clamp(-BOTTOM, -TOP);
        if at != self.casket.at {
            self.casket.at = at;
            self.casket.speed = 0.0;
        }
        Ok(())
    }
}

impl Machine for Lowering {
    const FIELDS: &'static [&'static str] = &[
        "drop",
        "speed",
        "roller",
        "first",
        "second",
        "third",
        "governor",
        "governorRpm",
        "shoe",
        "hold",
        "tension",
        "radius",
        "paid",
        "heat",
        "strapAngle",
    ];

    fn spec(&self) -> Result<Vec<(&'static str, f64)>, Fault> {
        let [a, b, c] = &self.train;
        Ok(vec![
            ("insideLength", INSIDE[0]),
            ("insideWidth", INSIDE[1]),
            ("core", CORE),
            ("web", WEB),
            ("aside", ASIDE),
            ("top", TOP),
            ("bottom", BOTTOM),
            ("casketKg", CASKET),
            ("straps", STRAPS),
            ("stepUp", self.step_up()),
            ("toward1", a.toward),
            ("toward2", b.toward),
            ("toward3", c.toward),
            ("centre1", a.geometry.working_center_distance_m),
            ("centre2", b.geometry.working_center_distance_m),
            ("centre3", c.geometry.working_center_distance_m),
            ("thinning", a.thinning),
        ])
    }

    fn act(&mut self, input: &str, value: f64) -> Result<(), Fault> {
        match input {
            "hold" => self.ask_hold = value.clamp(0.0, 1.0),
            "raise" => {
                self.raise = value > 0.5;
                if self.raise {
                    self.ask_hold = 0.0;
                }
            }
            "drop" => {
                self.casket.at = -(TOP + (BOTTOM - TOP) * value.clamp(0.0, 1.0));
                self.casket.speed = 0.0;
            }
            other => {
                return Err(Fault::new(&format!(
                    "the lowering device has no input '{other}'"
                )));
            }
        }
        Ok(())
    }

    fn advance(&mut self, dt: f64) -> Result<(), Fault> {
        crate::substeps(dt, |h| self.substep(h))
    }

    fn read(&self, out: &mut Vec<f64>) {
        let drop = -self.casket.at;
        let roller = Self::turned(drop);
        let [a, b, c] = &self.train;
        // The weight drives the train, so each wheel presses its pinion the way it turns going down.
        let governor = -roller * self.step_up();
        let third = c.wheel_angle(governor, 1.0);
        let second = b.wheel_angle(third, -1.0);
        let first = a.wheel_angle(second, 1.0);
        let spin = self.casket.speed.abs() * Self::rate(drop) * self.step_up();
        let paid = Self::paid(drop);
        let lean = ASIDE.atan2(drop);
        // On the bottom the ground carries the casket, and the straps only what the crank takes up.
        let carried = if drop >= BOTTOM {
            self.push.min(CASKET * GRAVITY)
        } else {
            CASKET * GRAVITY
        };
        out.extend([
            drop,
            -self.casket.speed,
            roller,
            first,
            second,
            third,
            governor,
            spin * 60.0 / TAU,
            self.shoes(spin).0,
            self.hold,
            carried / (2.0 * STRAPS * lean.cos()),
            Self::radius(paid),
            paid,
            self.drag,
            lean,
        ]);
    }
}
