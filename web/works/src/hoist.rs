//! The door of the cremation chamber: a refractory door on two roller chains, lifted by a geared
//! brake motor, with a bolt that stays shot until a release is signed.
//!
//! Sizes: the 40 in (1.02 m) opening is American Crematory's published door width; chain and
//! sprockets are ANSI 60; gears are ISO 53 rack profile; the motor is a 1/2 hp four-pole.

use crate::axis::{Along, Axis, GRAVITY};
use crate::gears::{Mesh, spur};
use crate::{Fault, Machine};
use engine::fs_machine::elements::{
    ChainDriveSpec, ClutchBrakeSpec, HelicalSpringSpec, evaluate_chain_drive,
    evaluate_clutch_brake, evaluate_helical_spring,
};
use engine::fs_machine::{
    FailureModeCard, FailureModeValidityEnvelope, MachineFrameSpec, OrderPhaseConvention,
};
use std::f64::consts::{PI, TAU};

const OPENING: [f64; 2] = [1.02, 0.86];
const TRAVEL: f64 = 0.93;
/// Shell plate, frame channels, and castable refractory behind them.
const DOOR: [f64; 3] = [1.18, 1.00, 0.165];
const SHELL: f64 = 0.006_35;
const STEEL: f64 = 7850.0;
const CASTABLE: f64 = 1450.0;
const PITCH: f64 = 0.019_05;
const ROLLER: f64 = 0.011_91;
const SPROCKET: usize = 17;
const CHAIN_KG_PER_M: f64 = 2.0 * 1.47;
const COUNTERWEIGHT: f64 = 165.0;

/// Half a horsepower, 60 Hz, four poles.
const RATED_TORQUE: f64 = 2.05;
const BREAKDOWN: f64 = 2.7 * RATED_TORQUE;
const BREAKDOWN_SLIP: f64 = 0.19;
const SYNCHRONOUS: f64 = 60.0 * PI;
const ROTOR: f64 = 1.05e-3;
/// Fraction of the power each gear pair passes on.
const PAIR: f64 = 0.98;
/// The drive's ramp up, as a share of full supply per second, how much faster it ramps down, and its
/// creep near the ends of travel.
const RAMP: f64 = 1.0 / 1.1;
const RAMP_DOWN: f64 = 1.6;
const CREEP: f64 = 0.3;
const SLOW_ZONE: f64 = 0.11;

const BOLT_THROW: f64 = 0.032;
const BOLT_KG: f64 = 0.85;
const COIL: f64 = 95.0;
const BRAKE_GAP: f64 = 4.0e-4;
const BRAKE_PLATE: f64 = 0.35;

/// The hot face: castable 114 mm thick, heated to the working temperature behind a shut door.
const WALL: usize = 24;
const WALL_DEPTH: f64 = 0.114;
const WALL_K: f64 = 1.1;
const WALL_RHO_CP: f64 = 2.05e6;
const HOT: f64 = 1144.0;
const ROOM: f64 = 298.0;
const SIGMA: f64 = 5.670_374e-8;

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Locked,
    Unbolting,
    Opening,
    Open,
    Closing,
    Bolting,
}

pub struct Hoist {
    pub train: [Mesh; 3],
    door: Axis,
    door_kg: f64,
    brake: ClutchBrakeSpec,
    brake_spring: HelicalSpringSpec,
    bolt_spring: HelicalSpringSpec,
    stage: Stage,
    supply: f64,
    motor_torque: f64,
    brake_torque: f64,
    brake_gap: f64,
    brake_speed: f64,
    bolt: f64,
    bolt_speed: f64,
    wall: [f64; WALL],
    lost: f64,
    signed: bool,
    wanted: bool,
    refused: f64,
}

fn spring(id: &str, wire: f64, coil: f64, turns: f64, free: f64) -> HelicalSpringSpec {
    HelicalSpringSpec {
        id: id.to_owned(),
        frame: MachineFrameSpec::default(),
        wire_diameter_m: wire,
        mean_coil_diameter_m: coil,
        active_coils: turns,
        shear_modulus_pa: 79.3e9,
        free_length_m: free,
        solid_length_m: (turns + 2.0) * wire,
        shear_yield_pa: 800.0e6,
    }
}

impl Hoist {
    pub fn new() -> Result<Self, Fault> {
        let thin = 4.0e-5;
        let train = [
            Mesh::new(
                spur("motor pinion", 18, 0.0015, 0.0, 0.020),
                spur("first wheel", 90, 0.0015, 0.0, 0.018),
                thin,
                (-28.0_f64).to_radians(),
            )?,
            Mesh::new(
                spur("second pinion", 18, 0.0025, 0.0, 0.030),
                spur("second wheel", 81, 0.0025, 0.0, 0.028),
                thin * 1.5,
                24.0_f64.to_radians(),
            )?,
            Mesh::new(
                spur("third pinion", 18, 0.004, 0.0, 0.045),
                spur("third wheel", 72, 0.004, 0.0, 0.042),
                thin * 2.0,
                (-14.0_f64).to_radians(),
            )?,
        ];
        let [w, h, d] = DOOR;
        let shell = STEEL * SHELL * (w * h + 2.0 * (w + h) * d);
        let lining = CASTABLE * (w - 0.05) * (h - 0.05) * (d - SHELL - 0.02);
        let door_kg = shell + lining;
        let card = FailureModeCard {
            card_id: "motor-brake-organic-lining".to_owned(),
            mode_name: "dry_friction".to_owned(),
            citation: "Shigley, Mechanical Engineering Design, table 16-3: moulded lining on steel, 0.25 to 0.45".to_owned(),
            validity: FailureModeValidityEnvelope { temp_k_range: (230.0, 500.0), speed_rpm_range: (0.0, 5000.0), load_n_range: (0.0, 2000.0) },
            primary_limit: 0.35,
            empirical_only: true,
        };
        let brake = ClutchBrakeSpec {
            id: "motor brake".to_owned(),
            frame: MachineFrameSpec::default(),
            friction_faces: 2,
            inner_radius_m: 0.030,
            outer_radius_m: 0.046,
            friction_coeff: 0.35,
            thermal_mass_j_per_k: 210.0,
            friction_card: card,
        };
        let mut wall = [ROOM; WALL];
        for (i, t) in wall.iter_mut().enumerate() {
            *t = HOT - (HOT - 560.0) * i as f64 / WALL as f64;
        }
        Ok(Self {
            train,
            door: Axis::new(
                "door",
                &Along::Slide,
                door_kg,
                door_kg * (w * w + h * h) / 12.0,
            )?,
            door_kg,
            brake,
            brake_spring: spring("brake spring", 0.0018, 0.012, 6.0, 0.030),
            bolt_spring: spring("bolt spring", 0.0016, 0.022, 14.0, 0.110),
            stage: Stage::Locked,
            supply: 0.0,
            motor_torque: 0.0,
            brake_torque: 0.0,
            brake_gap: 0.0,
            brake_speed: 0.0,
            bolt: 0.0,
            bolt_speed: 0.0,
            wall,
            lost: 0.0,
            signed: false,
            wanted: false,
            refused: 0.0,
        })
    }

    fn sprocket_radius() -> f64 {
        PITCH / (2.0 * (PI / SPROCKET as f64).sin())
    }

    /// The head shaft's angle for a door height. The chain wraps a polygon, so the door runs a
    /// little faster at the middle of each link than at its ends.
    fn head_angle(at: f64) -> f64 {
        let links = (at / PITCH).floor();
        let within = at - links * PITCH - PITCH / 2.0;
        (links + 0.5) * TAU / SPROCKET as f64 + (within / Self::sprocket_radius()).asin()
    }

    /// Radians the head shaft turns for each metre the door moves here.
    fn head_rate(at: f64) -> f64 {
        let within = at - (at / PITCH).floor() * PITCH - PITCH / 2.0;
        let r = Self::sprocket_radius();
        1.0 / (r * r - within * within).sqrt()
    }

    fn reduction(&self) -> f64 {
        self.train.iter().map(Mesh::ratio).product()
    }

    fn brake_spring_force(&self) -> Result<f64, Fault> {
        // Three springs, pressed 9 mm when the brake is on and by the air gap more when it is off.
        Ok(3.0 * evaluate_helical_spring(&self.brake_spring, 0.009 + self.brake_gap)?.1)
    }

    fn controls(&mut self) {
        let shut = self.door.at <= 1.0e-4 && self.door.speed.abs() < 1.0e-3;
        let up = self.door.at >= TRAVEL - 1.0e-4;
        self.stage = match self.stage {
            Stage::Locked if self.wanted && self.signed => Stage::Unbolting,
            Stage::Unbolting if !self.wanted => Stage::Bolting,
            Stage::Unbolting if self.bolt >= BOLT_THROW * 0.97 => Stage::Opening,
            Stage::Opening if !self.wanted => Stage::Closing,
            Stage::Opening if up => Stage::Open,
            Stage::Open if !self.wanted => Stage::Closing,
            Stage::Closing if self.wanted && self.signed => Stage::Opening,
            Stage::Closing if shut => {
                // One signature opens the door once.
                self.signed = false;
                Stage::Bolting
            }
            Stage::Bolting if self.wanted && self.signed => Stage::Unbolting,
            Stage::Bolting if self.bolt <= BOLT_THROW * 0.03 => Stage::Locked,
            same => same,
        };
    }

    fn substep(&mut self, dt: f64) -> Result<(), Fault> {
        self.controls();
        let way = match self.stage {
            Stage::Opening => 1.0,
            Stage::Closing => -1.0,
            _ => 0.0,
        };
        // The drive ramps the supply up, slows near the end of travel, and ramps it down. It is off
        // while the brake is on, and starts again from nothing.
        let left = if way > 0.0 {
            TRAVEL - self.door.at
        } else {
            self.door.at
        };
        let ask = way * if left < SLOW_ZONE { CREEP } else { 1.0 };
        let slowing = ask.abs() < self.supply.abs() || ask * self.supply < 0.0;
        let ramp = if slowing { RAMP * RAMP_DOWN } else { RAMP };
        self.supply = if way == 0.0 {
            0.0
        } else {
            self.supply + (ask - self.supply).clamp(-ramp * dt, ramp * dt)
        };

        // Springs clamp the brake; the coil pulls the plate off the lining.
        let energized = way != 0.0;
        let clamp = self.brake_spring_force()?;
        let pull = if energized { 1.9 * clamp } else { 0.0 };
        self.brake_speed += (pull - clamp) / BRAKE_PLATE * dt;
        self.brake_gap += self.brake_speed * dt;
        if self.brake_gap <= 0.0 || self.brake_gap >= BRAKE_GAP {
            self.brake_gap = self.brake_gap.clamp(0.0, BRAKE_GAP);
            self.brake_speed = 0.0;
        }

        // The bolt: a spring shoots it, a coil withdraws it.
        let (_, shoot, ..) = evaluate_helical_spring(&self.bolt_spring, 0.018 + self.bolt)?;
        let coil = if matches!(self.stage, Stage::Locked | Stage::Bolting) {
            0.0
        } else {
            COIL
        };
        let drag = 14.0 * self.bolt_speed;
        self.bolt_speed += (coil - shoot - drag) / BOLT_KG * dt;
        self.bolt += self.bolt_speed * dt;
        if self.bolt <= 0.0 || self.bolt >= BOLT_THROW {
            self.bolt = self.bolt.clamp(0.0, BOLT_THROW);
            self.bolt_speed *= -0.18;
        }

        // Everything is referred to the door through the chain and the gears.
        let head = Self::head_rate(self.door.at);
        let gearing = head * self.reduction();
        let rotor = self.door.speed * gearing;
        // Kloss's curve about the drive's present frequency.
        let slip = (self.supply * SYNCHRONOUS - rotor) / SYNCHRONOUS;
        self.motor_torque = if energized {
            2.0 * BREAKDOWN * slip * BREAKDOWN_SLIP
                / (slip * slip + BREAKDOWN_SLIP * BREAKDOWN_SLIP)
        } else {
            0.0
        };
        self.brake_torque = if self.brake_gap > 0.0 {
            0.0
        } else {
            evaluate_clutch_brake(&self.brake, clamp, rotor, ROTOR, 310.0)?.torque_uniform_wear_nm
        };
        // Each pair of gears loses a little, in whichever direction the power runs.
        let power = self.motor_torque * rotor;
        let pass = PAIR.powi(3);
        let drive = self.motor_torque * gearing * if power >= 0.0 { pass } else { 1.0 / pass };
        let chain = CHAIN_KG_PER_M * (2.0 * self.door.at - TRAVEL);
        let counter = (COUNTERWEIGHT + chain) * GRAVITY;
        let guides = 38.0 + 0.006 * self.door_kg * GRAVITY;
        let grip = guides + self.brake_torque * gearing;
        let wheels: f64 = self
            .shaft_inertias()
            .iter()
            .zip(self.shaft_rates())
            .map(|(i, rate)| i * (rate * head).powi(2))
            .sum();
        let reflected =
            COUNTERWEIGHT + CHAIN_KG_PER_M * TRAVEL + ROTOR * gearing * gearing + wheels;
        self.door.advance(drive + counter, grip, reflected, dt)?;
        if self.door.at < 0.0 || self.door.at > TRAVEL {
            self.door.at = self.door.at.clamp(0.0, TRAVEL);
            self.door.speed = 0.0;
        }
        self.refused = (self.refused - dt).max(0.0);
        Ok(())
    }

    /// Solid steel wheels: the inertia of each of the three slower shafts.
    fn shaft_inertias(&self) -> [f64; 3] {
        self.train.each_ref().map(|mesh| {
            let (r, b) = (mesh.wheel.pitch_radius_m(), mesh.wheel.face_width_m);
            0.62 * PI / 2.0 * STEEL * b * r.powi(4)
        })
    }

    /// How fast each of those shafts turns for one turn of the head shaft.
    fn shaft_rates(&self) -> [f64; 3] {
        let [_, b, c] = self.train.each_ref().map(Mesh::ratio);
        [b * c, c, 1.0]
    }

    /// The hot face cools by radiating through whatever the door has uncovered.
    fn heat(&mut self, dt: f64) {
        let dx = WALL_DEPTH / WALL as f64;
        let bare = (self.door.at / OPENING[1]).min(1.0);
        let fine = (dt / 0.05).ceil().max(1.0);
        let h = dt / fine;
        for _ in 0..fine as usize {
            let face = self.wall[0];
            // The walls see one another; only the share of the view that is open doorway gets out.
            let area = OPENING[0] * OPENING[1] * bare;
            let hot_area = 9.5;
            let out = 0.85 * SIGMA * (face.powi(4) - ROOM.powi(4)) * area / hot_area;
            self.lost = out * hot_area / 1000.0;
            let burner = if self.stage == Stage::Locked && face < HOT {
                9000.0
            } else {
                0.0
            };
            let mut next = self.wall;
            for (i, t) in next.iter_mut().enumerate() {
                let inward = if i == 0 {
                    burner - out
                } else {
                    WALL_K * (self.wall[i - 1] - self.wall[i]) / dx
                };
                let onward = if i + 1 == WALL {
                    6.0 * (self.wall[i] - ROOM)
                } else {
                    WALL_K * (self.wall[i] - self.wall[i + 1]) / dx
                };
                *t += (inward - onward) * h / (WALL_RHO_CP * dx);
            }
            self.wall = next;
        }
    }
}

impl Machine for Hoist {
    const FIELDS: &'static [&'static str] = &[
        "door",
        "speed",
        "motor",
        "first",
        "second",
        "head",
        "motorRpm",
        "torque",
        "brakeTorque",
        "brakeGap",
        "bolt",
        "chain",
        "hotFace",
        "heatLost",
        "stage",
        "signed",
        "refused",
    ];

    fn spec(&self) -> Result<Vec<(&'static str, f64)>, Fault> {
        let (radius, chordal, _) = evaluate_chain_drive(
            &ChainDriveSpec {
                id: "door chain".to_owned(),
                frame: MachineFrameSpec::default(),
                pitch_m: PITCH,
                sprocket_teeth: SPROCKET,
            },
            2.0,
            OrderPhaseConvention::standard_ccw("head shaft"),
        )?;
        let [a, b, c] = &self.train;
        Ok(vec![
            ("openingWidth", OPENING[0]),
            ("openingHeight", OPENING[1]),
            ("travel", TRAVEL),
            ("doorWidth", DOOR[0]),
            ("doorHeight", DOOR[1]),
            ("doorDepth", DOOR[2]),
            ("doorKg", self.door_kg),
            ("counterweightKg", COUNTERWEIGHT),
            ("pitch", PITCH),
            ("roller", ROLLER),
            ("sprocketTeeth", SPROCKET as f64),
            ("sprocketRadius", radius),
            ("chordal", chordal),
            ("reduction", self.reduction()),
            ("toward1", a.toward),
            ("toward2", b.toward),
            ("toward3", c.toward),
            ("centre1", a.geometry.working_center_distance_m),
            ("centre2", b.geometry.working_center_distance_m),
            ("centre3", c.geometry.working_center_distance_m),
            ("contact1", a.geometry.transverse_contact_ratio),
            ("contact2", b.geometry.transverse_contact_ratio),
            ("contact3", c.geometry.transverse_contact_ratio),
            ("boltThrow", BOLT_THROW),
            ("brakeGap", BRAKE_GAP),
        ])
    }

    fn act(&mut self, input: &str, value: f64) -> Result<(), Fault> {
        match input {
            "sign" => {
                self.signed = value > 0.5;
                // Taken back before the door is up, it stops the opening.
                if !self.signed && matches!(self.stage, Stage::Unbolting | Stage::Opening) {
                    self.wanted = false;
                }
            }
            "want" => {
                let ask = value > 0.5;
                if ask && !self.signed && self.stage != Stage::Open {
                    // Asking is not enough: without a signature the request is dropped.
                    self.refused = 1.6;
                } else {
                    self.wanted = ask;
                }
            }
            other => return Err(Fault::new(&format!("the hoist has no input '{other}'"))),
        }
        Ok(())
    }

    fn advance(&mut self, dt: f64) -> Result<(), Fault> {
        crate::substeps(dt, |h| self.substep(h))?;
        self.heat(dt);
        Ok(())
    }

    fn read(&self, out: &mut Vec<f64>) {
        // The counterweight never balances the whole door, so its weight always presses the same
        // flanks together.
        let head = Self::head_angle(self.door.at);
        let [a, b, c] = &self.train;
        let motor = -head * self.reduction();
        let first = a.wheel_angle(motor, -1.0);
        let second = b.wheel_angle(first, 1.0);
        let third = c.wheel_angle(second, -1.0);
        let rate = Self::head_rate(self.door.at) * self.reduction();
        out.extend([
            self.door.at,
            self.door.speed,
            motor,
            first,
            second,
            third,
            self.door.speed * rate * 60.0 / TAU,
            self.motor_torque,
            self.brake_torque,
            self.brake_gap,
            self.bolt,
            head,
            self.wall[0],
            self.lost,
            f64::from(self.stage as u8),
            f64::from(u8::from(self.signed)),
            self.refused,
        ]);
    }
}
