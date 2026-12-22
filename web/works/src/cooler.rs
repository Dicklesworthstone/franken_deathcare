//! A refrigerator with one or two columns of three bays, and the hydraulic scissor lift that
//! brings a tray level with any of them. A door swings through the space the lift needs, so the lift
//! waits in front of the other column until the door is open, then docks. The tray rolls across on
//! the deck's rollers.
//!
//! Heat comes in through 100 mm of foam and through any open door (Gosney and Olama's formula for
//! cold rooms). A thermostat runs a small condensing unit whose capacity follows from its coil and
//! condenser temperatures.

use crate::axis::{Along, Axis, GRAVITY};
use crate::{Fault, Machine};
use std::collections::VecDeque;
use std::f64::consts::{FRAC_PI_2, TAU};

const BAYS: usize = 6;
/// Height of the tray's underside in each tier.
const TIERS: [f64; 3] = [0.42, 0.96, 1.50];
/// Middle of each column of bays, across the front. A single column is the second, and the lift
/// still waits in front of where the first would be.
const COLUMNS: [f64; 2] = [-0.5, 0.5];
/// Tray length and the distance it rolls between the deck and its bay.
const TRAY: f64 = 2.02;
const ROLL: f64 = 2.16;
/// The scissor: arm length, height of its lower pins and depth of the deck above its upper pins,
/// and where the cylinder is pinned along the base and along the arm.
const ARM: f64 = 1.65;
const BASE: f64 = 0.13;
const DECK: f64 = 0.09;
const PINS: [f64; 2] = [0.35, 0.95];
const DECK_KG: f64 = 74.0;
const TRAY_KG: f64 = 98.0;
/// Cylinder area for a 70 mm bore, the oil in the hose and below the piston when the rod is all the
/// way in, the rod's length then, stiffness of the oil, the pump's best flow, and the relief valve.
const BORE: f64 = 3.848e-3;
const OIL: f64 = 1.5e-4;
const ROD_IN: f64 = 0.6;
const BULK: f64 = 1.1e9;
const FLOW: f64 = 9.5e-5;
const RELIEF: f64 = 1.75e7;
/// The valve's top deck speed, how fast it opens and closes, and how near level it shuts.
const CRUISE: f64 = 0.14;
const RAMP: f64 = 0.15;
const LEVEL: f64 = 0.0015;
/// Friction in the pins and seals: some of its own, some for every newton in the rod, and the
/// grease's drag in N s/m at the deck.
const PINCH: f64 = 40.0;
const RUB: f64 = 0.0045;
const DRAG: f64 = 600.0;
/// The lift's own frame, which moves sideways with everything on it.
const FRAME_KG: f64 = 96.0;

/// The box: conductance of its walls, heat held by its liner and air, and one doorway.
const WALLS: f64 = 7.9;
const LINER: f64 = 9.5e4;
const DOORWAY: [f64; 2] = [0.74, 0.52];
const ROOM: f64 = 21.0;
const SET: f64 = 3.0;
const BAND: f64 = 1.0;
const COIL: f64 = 210.0;
const CONDENSER: f64 = 165.0;
/// The evaporator fan's motor, which never stops, in watts.
const EVAPORATOR_FAN: f64 = 60.0;
const COMPRESSOR_RPM: f64 = 3480.0;

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Idle,
    Lifting,
    Opening,
    Docking,
    Rolling,
    Backing,
    Shutting,
    Lowering,
}
#[derive(Clone, Copy)]
struct Job {
    bay: usize,
    stow: bool,
}

pub struct Cooler {
    columns: usize,
    deck: Axis,
    across: Axis,
    pressure: f64,
    flow: f64,
    /// Deck speed the valve is set for, and the weight on the deck, which settles in a moment.
    valve: f64,
    resting: f64,
    tray: Axis,
    carrying: bool,
    doors: Vec<Axis>,
    full: [bool; BAYS],
    jobs: VecDeque<Job>,
    now: Option<Job>,
    stage: Stage,
    air: f64,
    liner: f64,
    coil: f64,
    condenser: f64,
    running: bool,
    compressor: f64,
    fans: [f64; 2],
    turned: [f64; 2],
    watts: f64,
    removed: f64,
}

impl Cooler {
    pub fn new(columns: usize) -> Result<Self, Fault> {
        let mut deck = Axis::new("deck", &Along::Slide, DECK_KG, 20.0)?;
        deck.at = TIERS[0];
        let doors = (0..BAYS)
            .map(|i| {
                Axis::new(
                    &format!("door {i}"),
                    &Along::Turn,
                    16.0,
                    16.0 * DOORWAY[0] * DOORWAY[0] / 3.0,
                )
            })
            .collect::<Result<_, _>>()?;
        let mut cooler = Self {
            columns: columns.clamp(1, 2),
            deck,
            across: Axis::new("lift", &Along::Level, FRAME_KG + DECK_KG, 40.0)?,
            pressure: 0.0,
            flow: 0.0,
            valve: 0.0,
            resting: 0.0,
            tray: Axis::new("tray", &Along::Level, TRAY_KG, 30.0)?,
            carrying: false,
            doors,
            full: [false; BAYS],
            jobs: VecDeque::new(),
            now: None,
            stage: Stage::Idle,
            air: SET,
            liner: SET,
            coil: SET,
            condenser: ROOM,
            running: false,
            compressor: 0.0,
            fans: [0.0; 2],
            turned: [0.0; 2],
            watts: 0.0,
            removed: 0.0,
        };
        cooler.pressure = cooler.load() * GRAVITY / (BORE * Self::leverage(cooler.deck.at).1);
        Ok(cooler)
    }

    fn bays(&self) -> usize {
        TIERS.len() * self.columns
    }

    /// The tier and the column a bay is in.
    fn place(&self, bay: usize) -> (usize, usize) {
        if self.columns == 1 {
            (bay, 1)
        } else {
            (bay / 2, bay % 2)
        }
    }

    /// The arms' angle at a deck height, and how far the rod moves for each metre of lift.
    fn leverage(height: f64) -> (f64, f64) {
        let angle = ((height - BASE - DECK) / ARM).clamp(0.05, 0.95).asin();
        let rod = Self::rod(angle);
        (
            angle,
            PINS[0] * PINS[1] * angle.sin() / (rod * ARM * angle.cos()),
        )
    }

    fn rod(angle: f64) -> f64 {
        (PINS[0].powi(2) + PINS[1].powi(2) - 2.0 * PINS[0] * PINS[1] * angle.cos()).sqrt()
    }

    /// What stands on the lift: the deck and as much of the tray as has not rolled off it.
    fn load(&self) -> f64 {
        let share = if self.carrying {
            1.0 - self.tray.at / ROLL
        } else {
            0.0
        };
        DECK_KG + TRAY_KG * share.clamp(0.0, 1.0)
    }

    fn lift(&mut self, target: f64, dt: f64) -> Result<(), Fault> {
        let (angle, lever) = Self::leverage(self.deck.at);
        // The valve opens gently, slackens as the deck comes level, then shuts and holds the oil.
        let left = target - self.deck.at;
        let ask = if left.abs() > LEVEL {
            (1.6 * left).clamp(-CRUISE, CRUISE)
        } else {
            0.0
        };
        self.valve += (ask - self.valve).clamp(-RAMP * dt, RAMP * dt);
        let through = (self.valve * lever * BORE).clamp(-FLOW, FLOW);
        self.flow += (through - self.flow) * dt / 0.05;
        if ask == 0.0 && self.valve.abs() < 1.0e-4 {
            self.flow = 0.0;
        }
        // The less oil there is, the stiffer it stands.
        let oil = OIL + BORE * (Self::rod(angle) - ROD_IN);
        self.pressure += BULK / oil * (self.flow - BORE * self.deck.speed * lever) * dt;
        self.pressure = self.pressure.clamp(0.0, RELIEF);
        self.resting += (self.load() - DECK_KG - self.resting) * dt / 0.25;
        let push = self.pressure * BORE;
        self.deck.advance(
            push * lever - self.resting * GRAVITY - DRAG * self.deck.speed,
            PINCH + RUB * push,
            self.resting,
            dt,
        )
    }

    /// Walks the lift along its rails until it stands in front of a column.
    fn walk(&mut self, target: f64, dt: f64) -> Result<bool, Fault> {
        let left = target - self.across.at;
        if left == 0.0 {
            return Ok(true);
        }
        let want = left.signum() * (1.5 * left.abs()).clamp(0.06, 0.45);
        let push = (700.0 * (want - self.across.speed)).clamp(-150.0, 150.0);
        let on_deck = self.load() - DECK_KG;
        let grip = 0.012 * (FRAME_KG + DECK_KG + on_deck) * GRAVITY;
        self.across.advance(push, grip, on_deck, dt)?;
        if (target - self.across.at) * left.signum() <= 5.0e-4 {
            self.across.at = target;
            self.across.speed = 0.0;
        }
        Ok(false)
    }

    fn swing(&mut self, bay: usize, target: f64, dt: f64) -> Result<bool, Fault> {
        let Some(door) = self.doors.get_mut(bay) else {
            return Ok(true);
        };
        // An arm pushes the door and eases off as it gets there; the gasket's magnet does the rest.
        let push = (16.0 * (target - door.at) - 9.5 * door.speed).clamp(-14.0, 14.0);
        door.advance(push, 0.12, 0.0, dt)?;
        if door.at < 0.0 {
            // It meets the frame; the gasket takes most of the knock.
            door.at = 0.0;
            door.speed *= -0.12;
        }
        if (door.at - target).abs() < 0.012 && door.speed.abs() < 0.05 {
            door.at = target;
            door.speed = 0.0;
            return Ok(true);
        }
        Ok(false)
    }

    fn substep(&mut self, dt: f64) -> Result<(), Fault> {
        if self.now.is_none() {
            self.now = self.jobs.pop_front();
            if let Some(job) = self.now {
                self.stage = Stage::Lifting;
                self.carrying = job.stow;
                self.tray.at = if job.stow { 0.0 } else { ROLL };
                self.tray.speed = 0.0;
            }
        }
        let Some(job) = self.now else {
            return self.lift(TIERS[0], dt);
        };
        let (tier, column) = self.place(job.bay);
        let level = TIERS[tier];
        self.lift(
            if self.stage == Stage::Lowering {
                TIERS[0]
            } else {
                level
            },
            dt,
        )?;
        let there = match self.stage {
            // Clear of the door, in front of the other column.
            Stage::Lifting | Stage::Backing => self.walk(COLUMNS[1 - column], dt)?,
            Stage::Docking => self.walk(COLUMNS[column], dt)?,
            _ => false,
        };
        match self.stage {
            Stage::Idle => {}
            Stage::Lifting => {
                if there && (self.deck.at - level).abs() < 0.004 && self.deck.speed.abs() < 0.01 {
                    self.stage = Stage::Opening;
                }
            }
            Stage::Opening => {
                if self.swing(job.bay, 1.9, dt)? {
                    self.stage = Stage::Docking;
                }
            }
            Stage::Docking => {
                if there {
                    self.stage = Stage::Rolling;
                    self.carrying = true;
                    if !job.stow {
                        self.set_full(job.bay, false);
                    }
                }
            }
            Stage::Rolling => {
                let end = if job.stow { ROLL } else { 0.0 };
                let left = end - self.tray.at;
                // A walking push that slackens near the stop.
                let want = left.signum() * (1.3 * left.abs()).clamp(0.09, 0.42);
                let push = (260.0 * (want - self.tray.speed)).clamp(-70.0, 70.0);
                self.tray
                    .advance(push, 0.012 * TRAY_KG * GRAVITY, 0.0, dt)?;
                if (end - self.tray.at) * left.signum() <= 0.002 {
                    self.tray.at = end;
                    self.tray.speed = 0.0;
                    self.stage = Stage::Backing;
                    if job.stow {
                        self.set_full(job.bay, true);
                        self.carrying = false;
                    }
                }
            }
            Stage::Backing => {
                if there {
                    self.stage = Stage::Shutting;
                }
            }
            Stage::Shutting => {
                if self.swing(job.bay, 0.0, dt)? {
                    self.stage = Stage::Lowering;
                }
            }
            Stage::Lowering => {
                if (self.deck.at - TIERS[0]).abs() < 0.004 && self.deck.speed.abs() < 0.01 {
                    self.stage = Stage::Idle;
                    self.now = None;
                    self.carrying &= self.jobs.is_empty();
                }
            }
        }
        Ok(())
    }

    /// Whether a bay will hold a tray once the work already asked for is done.
    fn will_hold(&self, bay: usize) -> bool {
        self.now
            .iter()
            .chain(&self.jobs)
            .rfind(|job| job.bay == bay)
            .map_or_else(|| self.full.get(bay) == Some(&true), |job| job.stow)
    }

    fn set_full(&mut self, bay: usize, full: bool) {
        if let Some(b) = self.full.get_mut(bay) {
            *b = full;
        }
    }

    /// Air density at a temperature in Celsius.
    fn density(t: f64) -> f64 {
        101_325.0 / (287.05 * (t + 273.15))
    }

    fn chill(&mut self, dt: f64) {
        let open: f64 = self
            .doors
            .iter()
            .map(|d| d.at.clamp(0.0, FRAC_PI_2).sin())
            .sum();
        let (inside, outside) = (Self::density(self.air), Self::density(ROOM));
        let [wide, tall] = DOORWAY;
        let ratio = (1.0 - outside / inside).max(0.0);
        let shape = (2.0 / (1.0 + (inside / outside).cbrt())).powf(1.5);
        // 1005 J/kg for the air and a little more for its moisture.
        let through = 0.221
            * wide
            * tall
            * open
            * inside
            * 1290.0
            * (ROOM - self.air)
            * ratio.sqrt()
            * (GRAVITY * tall).sqrt()
            * shape;
        // A single column has a little over half the walls and half the lining.
        let share = if self.columns == 1 { 0.58 } else { 1.0 };
        let walls = share * WALLS * (ROOM - self.liner);

        if self.air > SET + BAND {
            self.running = true;
        } else if self.air < SET - BAND {
            self.running = false;
        }
        let ask = f64::from(u8::from(self.running));
        self.compressor += (ask * COMPRESSOR_RPM - self.compressor) * dt / 0.35;
        self.fans[0] += (1550.0 - self.fans[0]) * dt / 0.9;
        self.fans[1] += (ask * 1075.0 - self.fans[1]) * dt / 1.2;
        for (angle, rpm) in self.turned.iter_mut().zip(self.fans) {
            *angle = (*angle + rpm * TAU / 60.0 * dt) % (TAU * 1000.0);
        }
        let duty = self.compressor / COMPRESSOR_RPM;
        // Capacity falls with a colder coil and a hotter condenser.
        let capacity =
            duty * (1450.0 + 48.0 * (self.coil + 8.0) - 14.0 * (self.condenser - 38.0)).max(0.0);
        let lift = (self.condenser - self.coil).max(12.0);
        let work = capacity * lift / ((self.coil + 273.15) * 0.46);
        self.watts = work + EVAPORATOR_FAN + 95.0 * ask;
        let coil_air = COIL * (0.15 + 0.85 * self.fans[0] / 1550.0) * (self.air - self.coil);
        self.removed = coil_air.max(0.0);
        self.coil += (coil_air - capacity) / 5200.0 * dt;
        self.condenser += (capacity + work
            - CONDENSER * (0.12 + 0.88 * self.fans[1] / 1075.0) * (self.condenser - ROOM))
            / 6100.0
            * dt;
        let swap = 120.0 * (self.liner - self.air);
        // The fan inside ends up as heat in the air it blows.
        self.air += (swap + through + EVAPORATOR_FAN - coil_air) / 1.9e4 * dt;
        self.liner += (walls - swap) / (share * LINER) * dt;
    }
}

impl Machine for Cooler {
    const FIELDS: &'static [&'static str] = &[
        "height",
        "angle",
        "rod",
        "pressure",
        "tray",
        "carrying",
        "bay",
        "stage",
        "door0",
        "door1",
        "door2",
        "door3",
        "door4",
        "door5",
        "full0",
        "full1",
        "full2",
        "full3",
        "full4",
        "full5",
        "air",
        "coil",
        "condenser",
        "compressorRpm",
        "evaporatorFan",
        "condenserFan",
        "watts",
        "removed",
        "waiting",
        "across",
    ];

    fn spec(&self) -> Result<Vec<(&'static str, f64)>, Fault> {
        Ok(vec![
            ("bays", self.bays() as f64),
            ("column", COLUMNS[1]),
            ("tier0", TIERS[0]),
            ("tier1", TIERS[1]),
            ("tier2", TIERS[2]),
            ("trayLength", TRAY),
            ("roll", ROLL),
            ("arm", ARM),
            ("base", BASE),
            ("deck", DECK),
            ("pinBase", PINS[0]),
            ("pinArm", PINS[1]),
            ("doorWidth", DOORWAY[0]),
            ("doorHeight", DOORWAY[1]),
            ("set", SET),
        ])
    }

    fn act(&mut self, input: &str, value: f64) -> Result<(), Fault> {
        let bay = value.max(0.0) as usize;
        match input {
            // Fills the first `value` bays at once, with nothing moving.
            "fill" => {
                for (i, b) in self.full.iter_mut().enumerate() {
                    *b = i < bay;
                }
                self.jobs.clear();
                self.now = None;
                self.stage = Stage::Idle;
                self.carrying = false;
                for d in &mut self.doors {
                    d.at = 0.0;
                    d.speed = 0.0;
                }
            }
            // Stands a tray on the deck, or takes it off, while the lift is at rest.
            "load" if self.now.is_none() && self.jobs.is_empty() => {
                self.carrying = value > 0.5;
                (self.tray.at, self.tray.speed) = (0.0, 0.0);
            }
            // One tray to a bay: a full bay takes no other, and an empty one gives none.
            "stow" | "fetch"
                if bay < self.bays()
                    && self.jobs.len() < 12
                    && self.will_hold(bay) != (input == "stow") =>
            {
                self.jobs.push_back(Job {
                    bay,
                    stow: input == "stow",
                });
            }
            other => {
                return Err(Fault::new(&format!(
                    "the refrigerator cannot do '{other}' with {value}"
                )));
            }
        }
        Ok(())
    }

    fn advance(&mut self, dt: f64) -> Result<(), Fault> {
        crate::substeps(dt, |h| self.substep(h))?;
        let fine = (dt / 0.02).ceil().max(1.0);
        for _ in 0..fine as usize {
            self.chill(dt / fine);
        }
        Ok(())
    }

    fn read(&self, out: &mut Vec<f64>) {
        let (angle, _) = Self::leverage(self.deck.at);
        out.extend([
            self.deck.at,
            angle,
            Self::rod(angle),
            self.pressure,
            self.tray.at / ROLL,
            f64::from(u8::from(self.carrying)),
            self.now.map_or(-1.0, |j| j.bay as f64),
            f64::from(self.stage as u8),
        ]);
        out.extend(self.doors.iter().map(|d| d.at));
        out.extend(self.full.iter().map(|b| f64::from(u8::from(*b))));
        out.extend([
            self.air,
            self.coil,
            self.condenser,
            self.compressor,
            self.turned[0],
            self.turned[1],
            self.watts,
            self.removed,
            self.jobs.len() as f64,
            self.across.at,
        ]);
    }
}
