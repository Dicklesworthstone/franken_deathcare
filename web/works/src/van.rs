//! A van on the road. The rear axle follows the lane, whose bends are spirals and arcs like a real
//! road's, and the front wheels point where that needs them (Ackermann). A lane the van could not
//! steer is refused. The driver keeps to what is comfortable in corners and at stops, and the body
//! heaves, pitches and rolls on its four springs over an uneven road. The body is a chain of
//! joints on FrankenSim's articulated-body solver.
//!
//! x is to the van's left, y up, z ahead. Dimensions and weights are those of a minivan on a
//! 119.3 in wheelbase, loaded.

use crate::{Fault, Machine};
use engine::fs_ga::{Mat3, Se3, Vec3, Wrench};
use engine::fs_mbd::articulated::{
    ArticulatedModel, BaseState, JointModel, Link, SpatialInertia, forward_dynamics,
};
use std::f64::consts::{PI, TAU};

const WHEELBASE: f64 = 3.03;
const TRACK: [f64; 2] = [1.60, 1.61];
const TYRE: f64 = 0.352;
/// Sprung mass, its moments of inertia about the pitch and roll axes, how far it rides behind the
/// front axle, and its height above the axes the body turns about.
const SPRUNG: f64 = 2010.0;
const PITCHING: f64 = 3650.0;
const ROLLING: f64 = 890.0;
const AHEAD: f64 = 1.36;
const ABOVE: [f64; 2] = [0.36, 0.44];
/// Springs and dampers for each front and rear wheel, and the anti-roll bars.
const SPRING: [f64; 2] = [32_500.0, 36_000.0];
const DAMPER: [f64; 2] = [2950.0, 3150.0];
const BAR: [f64; 2] = [21_000.0, 11_000.0];
const UNSPRUNG: f64 = 46.0;
const TYRE_RATE: f64 = 215_000.0;
const TYRE_DAMP: f64 = 240.0;
/// What the driver allows, m/s²: pulling away, braking, and sideways.
const PULL: f64 = 1.7;
const SLOW: f64 = 1.9;
const SIDE: f64 = 2.6;
/// Radius of a bend at the rear axle: what a driver takes given room, and the least. A minivan's
/// turning circle of 11.3 m between kerbs is 4.0 m here.
const WIDE: f64 = 7.0;
const TIGHT: f64 = 4.7;
/// Slight bends are drawn out over at least this length.
const EASY: f64 = 14.0;
/// Share of a bend's angle spent winding the wheel on, and again winding it off, in half turns of
/// that share: what a cramped bend leaves, and what a roomy one takes.
const WINDING: [f64; 2] = [0.3, 0.6];
/// The fastest the driver turns the front wheels, rad/s: about a turn and a quarter of the steering
/// wheel each second.
const HANDS: f64 = 0.5;
/// The lane is sampled at least this finely.
const GRID: f64 = 0.25;
const STEP: f64 = 1.0e-3;

/// Steps of the sum that turns headings into places, for each of the path's points.
const FINE: u32 = 10;

/// One bend: the wheel is wound on evenly, held, and wound off, so the path is a spiral, an arc and
/// a spiral. Lengths are for a unit radius until they leave.
struct Bend {
    turn: f64,
    radius: f64,
    /// Length of each spiral and of the arc.
    spiral: f64,
    arc: f64,
}

impl Bend {
    /// A bend through `turn` radians, from the tightest at 0 to the widest at 1.
    fn new(turn: f64, room: f64) -> Self {
        let angle = turn.abs().max(1.0e-6);
        let wide = WIDE.max(EASY / (angle * (1.0 + WINDING[1])));
        let share = WINDING[0] + room * (WINDING[1] - WINDING[0]);
        Self {
            turn,
            radius: TIGHT + room * (wide - TIGHT),
            spiral: share * angle,
            arc: (1.0 - share) * angle,
        }
    }

    fn length(&self) -> f64 {
        (2.0 * self.spiral + self.arc) * self.radius
    }

    /// The angle turned and the curvature at a distance into the bend.
    fn at(&self, along: f64) -> (f64, f64) {
        let whole = 2.0 * self.spiral + self.arc;
        let s = (along / self.radius).clamp(0.0, whole);
        let (turned, bent) = if s < self.spiral {
            (s * s / (2.0 * self.spiral), s / self.spiral)
        } else if s < self.spiral + self.arc {
            (s - self.spiral / 2.0, 1.0)
        } else {
            let left = whole - s;
            (
                self.spiral + self.arc - left * left / (2.0 * self.spiral),
                left / self.spiral,
            )
        };
        (
            turned * self.turn.signum(),
            bent * self.turn.signum() / self.radius,
        )
    }

    /// How far before the corner the bend begins.
    fn tangent(&self) -> f64 {
        const STEPS: u32 = 200;
        let step = self.length() / f64::from(STEPS);
        let (x, z) = (0..STEPS).fold((0.0, 0.0), |(x, z), i| {
            let (h, _) = self.at((f64::from(i) + 0.5) * step);
            (x + h.sin() * step, z + h.cos() * step)
        });
        x.hypot(z) / 2.0 / (self.turn / 2.0).cos()
    }
}

pub struct Van {
    model: ArticulatedModel,
    /// Heave, pitch and roll, and their speeds.
    body: [f64; 3],
    rates: [f64; 3],
    /// Height of each hub from rest, and its speed: front left, front right, rear left, rear right.
    hubs: [[f64; 2]; 4],
    spin: [f64; 4],
    path: Vec<[f64; 4]>,
    /// Distance between the path's points.
    grid: f64,
    limit: Vec<f64>,
    cruise: f64,
    along: f64,
    speed: f64,
    pull: f64,
    going: bool,
}

/// Where each wheel stands from the centre of mass: x to the left, z ahead.
fn stands(i: usize) -> [f64; 2] {
    let side = if i.is_multiple_of(2) { 0.5 } else { -0.5 };
    if i < 2 {
        [TRACK[0] * side, AHEAD]
    } else {
        [TRACK[1] * side, AHEAD - WHEELBASE]
    }
}

/// Height of the road under a wheel: an average street, the two tracks alike in the long waves only.
fn road(along: f64, left: bool) -> f64 {
    const WAVES: [(f64, f64, f64); 7] = [
        (19.0, 3.4, 0.3),
        (11.3, 2.3, 1.9),
        (6.1, 1.5, 4.1),
        (3.3, 0.9, 2.2),
        (1.9, 0.55, 5.0),
        (1.07, 0.3, 0.8),
        (0.61, 0.16, 3.3),
    ];
    WAVES
        .iter()
        .map(|(length, high, phase)| {
            let own = if left { 0.0 } else { 9.0 / length };
            high * 1.0e-3 * (TAU * along / length + phase + own).sin()
        })
        .sum()
}

impl Van {
    pub fn new() -> Result<Self, Fault> {
        let flat = |i: f64| Mat3 {
            m: [i, 0.0, 0.0, 0.0, i, 0.0, 0.0, 0.0, i],
        };
        let light = SpatialInertia::new(0.5, Vec3::new(0.0, 0.0, 0.0), flat(0.05))?;
        let shell = SpatialInertia::new(
            SPRUNG,
            Vec3::new(0.0, 0.0, 0.0),
            Mat3 {
                m: [PITCHING, 0.0, 0.0, 0.0, 4000.0, 0.0, 0.0, 0.0, ROLLING],
            },
        )?;
        let model = ArticulatedModel::new(vec![
            Link::new(
                "heave",
                None,
                Se3::identity(),
                JointModel::prismatic(Vec3::new(0.0, 1.0, 0.0), None)?,
                light,
            ),
            Link::new(
                "pitch",
                Some(0),
                Se3::identity(),
                JointModel::revolute(Vec3::new(1.0, 0.0, 0.0), None)?,
                light,
            ),
            Link::new(
                "roll",
                Some(1),
                Se3::identity(),
                JointModel::revolute(Vec3::new(0.0, 0.0, 1.0), None)?,
                shell,
            ),
        ])?;
        Ok(Self {
            model,
            body: [0.0; 3],
            rates: [0.0; 3],
            hubs: [[0.0; 2]; 4],
            spin: [0.0; 4],
            path: Vec::new(),
            grid: GRID,
            limit: Vec::new(),
            cruise: 13.4,
            along: 0.0,
            speed: 0.0,
            pull: 0.0,
            going: false,
        })
    }

    fn length(&self) -> f64 {
        self.path.len().saturating_sub(1) as f64 * self.grid
    }

    /// x, z, heading and curvature of the lane at a distance along it.
    fn lane(&self, along: f64) -> [f64; 4] {
        let f = (along / self.grid).max(0.0);
        let i = (f as usize).min(self.path.len().saturating_sub(2));
        let t = (f - i as f64).clamp(0.0, 1.0);
        match (self.path.get(i), self.path.get(i + 1)) {
            (Some(a), Some(b)) => std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t),
            _ => [0.0; 4],
        }
    }

    /// Lays the lane through a list of corners. Each is rounded as widely as its two legs allow.
    fn lay(&mut self, corners: &[[f64; 2]]) -> Result<(), Fault> {
        let legs: Vec<[f64; 2]> = corners
            .windows(2)
            .map(|w| [w[1][0] - w[0][0], w[1][1] - w[0][1]])
            .collect();
        let long: Vec<f64> = legs.iter().map(|l| l[0].hypot(l[1])).collect();
        // The comparison is this way round so that a corner that is not a number is refused as well.
        if long.is_empty() || !long.iter().all(|l| *l > 0.1 && *l < 1.0e5) {
            return Err(Fault::new(
                "a road needs two points, each apart from the last",
            ));
        }
        let heads: Vec<f64> = legs.iter().map(|l| l[0].atan2(l[1])).collect();
        let turns: Vec<f64> = heads
            .windows(2)
            .map(|h| (h[1] - h[0]).sin().atan2((h[1] - h[0]).cos()))
            .collect();
        if turns.iter().any(|t| t.abs() > 2.6) {
            return Err(Fault::new("the lane doubles back on itself"));
        }
        // What each corner needs at the least, and what it would take given room.
        let least: Vec<f64> = turns.iter().map(|t| Bend::new(*t, 0.0).tangent()).collect();
        let most: Vec<f64> = turns.iter().map(|t| Bend::new(*t, 1.0).tangent()).collect();
        let at =
            |list: &[f64], i: Option<usize>| i.and_then(|i| list.get(i)).copied().unwrap_or(0.0);
        let mut bends = Vec::with_capacity(turns.len());
        for (i, turn) in turns.iter().enumerate() {
            let mut room = f64::INFINITY;
            for (leg, other) in [(long[i], i.checked_sub(1)), (long[i + 1], Some(i + 1))] {
                // Two corners share the leg between them: first the least that each needs, then
                // what is left over, by how much more each would like.
                let spare = leg - least[i] - at(&least, other);
                let wish = most[i] - least[i] + at(&most, other) - at(&least, other);
                if wish > spare {
                    room = room.min(least[i] + spare * (most[i] - least[i]) / wish);
                }
            }
            if room < least[i] {
                return Err(Fault::new(
                    "the lane bends more sharply than the van can steer",
                ));
            }
            let (mut low, mut high) = (0.0, 1.0);
            if most[i] <= room {
                low = 1.0;
            } else {
                for _ in 0..40 {
                    let middle = f64::midpoint(low, high);
                    if Bend::new(*turn, middle).tangent() <= room {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
            }
            bends.push(Bend::new(*turn, low));
        }

        // Straights and bends in turn, each by where it starts and the heading there.
        let mut pieces: Vec<(f64, f64, Option<&Bend>)> = Vec::new();
        let (mut total, mut heading) = (0.0, heads[0]);
        for (i, leg) in long.iter().enumerate() {
            let cut = |b: Option<&Bend>| b.map_or(0.0, Bend::tangent);
            let before = i.checked_sub(1).and_then(|j| bends.get(j));
            pieces.push((total, heading, None));
            total += (leg - cut(before) - cut(bends.get(i))).max(0.0);
            if let Some(bend) = bends.get(i) {
                pieces.push((total, heading, Some(bend)));
                total += bend.length();
                heading += bend.turn;
            }
        }
        if total < 2.0 {
            return Err(Fault::new("the road is too short"));
        }
        let look = |along: f64| {
            let i = pieces.partition_point(|p| p.0 <= along).max(1) - 1;
            let (start, heading, bend) = pieces[i];
            let (turned, curve) = bend.map_or((0.0, 0.0), |b| b.at(along - start));
            (heading + turned, curve)
        };
        let count = (total / GRID).ceil();
        self.grid = total / count;
        self.path.clear();
        let [mut x, mut z] = corners[0];
        for i in 0..=count as usize {
            let (heading, curve) = look(i as f64 * self.grid);
            self.path.push([x, z, heading, curve]);
            for part in 0..FINE {
                let (h, _) =
                    look((i as f64 + (f64::from(part) + 0.5) / f64::from(FINE)) * self.grid);
                x += h.sin() * self.grid / f64::from(FINE);
                z += h.cos() * self.grid / f64::from(FINE);
            }
        }
        self.plan();
        Ok(())
    }

    /// The fastest the driver would go at each point: slow enough for the corner, and for what comes next.
    fn plan(&mut self) {
        self.limit = self
            .path
            .iter()
            .map(|p| self.cruise.min((SIDE / p[3].abs().max(1.0e-6)).sqrt()))
            .collect();
        if let Some(end) = self.limit.last_mut() {
            *end = 0.0;
        }
        // Nor faster than the wheel can be wound into the bend.
        let steer = |p: &[f64; 4]| (p[3] * WHEELBASE).atan();
        for (i, w) in self.path.windows(2).enumerate() {
            let wound = (steer(&w[1]) - steer(&w[0])).abs() / self.grid;
            self.limit[i] = self.limit[i].min(HANDS / wound.max(1.0e-6));
        }
        for i in (0..self.limit.len().saturating_sub(1)).rev() {
            self.limit[i] = self.limit[i]
                .min((self.limit[i + 1].powi(2) + 2.0 * SLOW * 0.85 * self.grid).sqrt());
        }
    }

    fn drive(&mut self, dt: f64) {
        let left = self.length() - self.along;
        let i = (((self.along + 0.25 * self.speed) / self.grid) as usize)
            .min(self.limit.len().saturating_sub(1));
        let want = if self.going {
            self.limit
                .get(i)
                .copied()
                .unwrap_or(0.0)
                .max(if left > 0.05 { 0.25 } else { 0.0 })
        } else {
            0.0
        };
        let ask = (2.4 * (want - self.speed))
            .clamp(-SLOW * 1.35, PULL * (1.0 - 0.35 * self.speed / 20.0));
        self.pull += (ask - self.pull) * dt / 0.2;
        self.speed = (self.speed + self.pull * dt).max(0.0);
        if self.going && left <= 0.02 {
            self.going = false;
            self.speed = 0.0;
        }
        if self.speed == 0.0 && want == 0.0 {
            self.pull = 0.0;
        }
        self.along = (self.along + self.speed * dt).min(self.length());
    }

    /// How fast each wheel rolls in a bend, as a share of the rear axle's speed.
    fn paces(curve: f64) -> [f64; 4] {
        std::array::from_fn(|i| {
            let [x, _] = stands(i);
            let across = 1.0 - curve * x;
            if i < 2 {
                across.hypot(curve * WHEELBASE)
            } else {
                across
            }
        })
    }

    fn ride(&mut self, dt: f64) -> Result<(), Fault> {
        let [_, _, _, curve] = self.lane(self.along);
        let mut effort = [0.0; 3];
        let lifts: [[f64; 2]; 4] = std::array::from_fn(|i| {
            let [x, z] = stands(i);
            let up = |q: &[f64; 3]| q[0] - z * q[1] + x * q[2];
            [up(&self.body), up(&self.rates)]
        });
        for i in 0..4 {
            let end = i / 2;
            let ([x, z], other) = (stands(i), i ^ 1);
            let squash = lifts[i][0] - self.hubs[i][0];
            let twist = squash - (lifts[other][0] - self.hubs[other][0]);
            let force = -SPRING[end] * squash
                - DAMPER[end] * (lifts[i][1] - self.hubs[i][1])
                - BAR[end] * twist;
            effort[0] += force;
            effort[1] -= z * force;
            effort[2] += x * force;
            let reached = self.along + z;
            let ground = road(reached, i.is_multiple_of(2));
            let rising = (road(reached + 0.02, i.is_multiple_of(2)) - ground) / 0.02 * self.speed;
            let hub = &mut self.hubs[i];
            let push = -force - TYRE_RATE * (hub[0] - ground) - TYRE_DAMP * (hub[1] - rising);
            hub[1] += push / UNSPRUNG * dt;
            hub[0] += hub[1] * dt;
        }
        // The body leans back when pulling away, dips when braking, and leans out of corners.
        effort[1] -= SPRUNG * self.pull * ABOVE[0];
        effort[2] += SPRUNG * self.speed * self.speed * curve * ABOVE[1];
        let none = Wrench::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0));
        // Heights are measured from where the springs already carry the weight.
        let out = forward_dynamics(
            &self.model,
            BaseState::stationary(Se3::identity()),
            &self.body,
            &self.rates,
            &effort,
            Vec3::new(0.0, 0.0, 0.0),
            &[none, none, none],
        )?;
        for (k, a) in out.generalized_acceleration.iter().take(3).enumerate() {
            self.rates[k] += a * dt;
            self.body[k] += self.rates[k] * dt;
        }
        for (turn, pace) in self.spin.iter_mut().zip(Self::paces(curve)) {
            *turn = (*turn + self.speed * pace / TYRE * dt) % (TAU * 1000.0);
        }
        Ok(())
    }
}

impl Machine for Van {
    const FIELDS: &'static [&'static str] = &[
        "x",
        "z",
        "heading",
        "speed",
        "pull",
        "steerLeft",
        "steerRight",
        "spin0",
        "spin1",
        "spin2",
        "spin3",
        "heave",
        "pitch",
        "roll",
        "hub0",
        "hub1",
        "hub2",
        "hub3",
        "progress",
        "going",
        "turning",
        "left",
    ];

    fn spec(&self) -> Result<Vec<(&'static str, f64)>, Fault> {
        Ok(vec![
            ("wheelbase", WHEELBASE),
            ("frontTrack", TRACK[0]),
            ("rearTrack", TRACK[1]),
            ("tyre", TYRE),
            ("ahead", AHEAD),
        ])
    }

    fn act(&mut self, input: &str, value: f64) -> Result<(), Fault> {
        match input {
            "go" => self.going = value > 0.5 && !self.path.is_empty(),
            "cruise" => {
                self.cruise = value.clamp(2.0, 30.0);
                self.plan();
            }
            // Puts the van at a share of the way, standing.
            "place" => {
                self.along = self.length() * value.clamp(0.0, 1.0);
                (self.speed, self.pull, self.going) = (0.0, 0.0, false);
                (self.body, self.rates, self.hubs) = ([0.0; 3], [0.0; 3], [[0.0; 2]; 4]);
            }
            other => return Err(Fault::new(&format!("the van has no input '{other}'"))),
        }
        Ok(())
    }

    fn course(&mut self, numbers: &[f64]) -> Result<(), Fault> {
        let corners: Vec<[f64; 2]> = numbers.as_chunks().0.to_vec();
        self.lay(&corners)?;
        self.act("place", 0.0)
    }

    fn advance(&mut self, dt: f64) -> Result<(), Fault> {
        let count = (dt / STEP).round().max(1.0);
        for _ in 0..count as usize {
            self.drive(dt / count);
            self.ride(dt / count)?;
        }
        Ok(())
    }

    fn read(&self, out: &mut Vec<f64>) {
        let [x, z, heading, curve] = self.lane(self.along);
        // The lane is the rear axle's; the van's own middle is half a wheelbase ahead.
        let (s, c) = heading.sin_cos();
        let steer = |i: usize| (curve * WHEELBASE).atan2(1.0 - curve * stands(i)[0]);
        out.extend([
            x + s * WHEELBASE / 2.0,
            z + c * WHEELBASE / 2.0,
            heading,
            self.speed,
            self.pull,
            steer(0),
            steer(1),
        ]);
        out.extend(self.spin);
        out.extend(self.body);
        out.extend(self.hubs.map(|h| h[0]));
        // Which way the next bend goes, for the indicators.
        let bend = self.lane(self.along + 9.0 + self.speed)[2] - heading;
        let length = self.length();
        out.extend([
            if length > 0.0 {
                self.along / length
            } else {
                0.0
            },
            f64::from(u8::from(self.going)),
            if self.going && bend.abs() > PI / 9.0 {
                bend.signum()
            } else {
                0.0
            },
            length - self.along,
        ]);
    }
}
