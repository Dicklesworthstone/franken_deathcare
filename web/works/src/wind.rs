//! Trees in the wind. Each species is a tapered trunk of green wood carrying its crown, on a root
//! plate that gives a little; its modes come from FrankenSim's generalized eigensolver and are stepped exactly by its modal
//! integrator. The wind is a turbulent boundary layer with Kaimal's spectrum, carried downwind.

use crate::Fault;
use engine::fs_math::c64::C64;
use engine::fs_modal::eigh_gen_dense;
use engine::fs_modal::time::{
    ModalAcousticMode, ModalAcousticState, ModalAcousticTimeBudget, ModalAcousticTimeModel,
};
use std::f64::consts::{PI, TAU};

const RATE: u32 = 60;
const AIR: f64 = 1.225;
const ROUGHNESS: f64 = 0.4;
const WAVES: usize = 18;
const PARTS: usize = 16;
/// How stiffly the roots hold the foot of the trunk, N·m/rad for each square metre of trunk diameter
/// squared: the anchorage over the rotation in pull tests of Norway spruce (Lundström, Jonas and
/// Volkwein, J. Exp. Bot. 59, 2008, table 3, trees 16 and 17).
const ROOTS: f64 = 1.4e7;

/// Green-wood stiffness (Pa) is from the Wood Handbook, table 5-3; masses of green wood from its
/// table 4-1 and moisture contents. The rest is form: how the trunk and crown share the height.
pub struct Species {
    pub name: &'static str,
    /// Trunk diameter at breast height over total height.
    pub slender: f64,
    pub stiffness: f64,
    pub density: f64,
    /// Crown base, as a share of height; crown width over height; share of the frontal box filled.
    pub base: f64,
    pub width: f64,
    pub fill: f64,
    /// Branches and leaves, kg per square metre of crown silhouette.
    pub load: f64,
    pub drag: f64,
    pub damping: f64,
}

pub const SPECIES: [Species; 8] = [
    Species {
        name: "white oak",
        slender: 0.036,
        stiffness: 8.6e9,
        density: 1000.0,
        base: 0.22,
        width: 1.0,
        fill: 0.80,
        load: 26.0,
        drag: 0.32,
        damping: 0.09,
    },
    Species {
        name: "sugar maple",
        slender: 0.031,
        stiffness: 10.7e9,
        density: 900.0,
        base: 0.20,
        width: 0.72,
        fill: 0.80,
        load: 22.0,
        drag: 0.30,
        damping: 0.09,
    },
    Species {
        name: "American elm",
        slender: 0.031,
        stiffness: 7.7e9,
        density: 865.0,
        base: 0.32,
        width: 0.85,
        fill: 0.68,
        load: 17.0,
        drag: 0.28,
        damping: 0.09,
    },
    Species {
        name: "Norway spruce",
        slender: 0.024,
        stiffness: 9.2e9,
        density: 700.0,
        base: 0.04,
        width: 0.38,
        fill: 0.52,
        load: 24.0,
        drag: 0.36,
        damping: 0.07,
    },
    Species {
        name: "eastern white pine",
        slender: 0.024,
        stiffness: 6.8e9,
        density: 580.0,
        base: 0.30,
        width: 0.42,
        fill: 0.62,
        load: 13.0,
        drag: 0.30,
        damping: 0.07,
    },
    Species {
        name: "eastern redcedar",
        slender: 0.030,
        stiffness: 4.5e9,
        density: 590.0,
        base: 0.02,
        width: 0.34,
        fill: 0.62,
        load: 20.0,
        drag: 0.36,
        damping: 0.08,
    },
    Species {
        name: "weeping willow",
        slender: 0.045,
        stiffness: 5.4e9,
        density: 800.0,
        base: 0.12,
        width: 0.95,
        fill: 0.84,
        load: 14.0,
        drag: 0.24,
        damping: 0.11,
    },
    Species {
        name: "boxwood",
        slender: 0.045,
        stiffness: 10.0e9,
        density: 1100.0,
        base: 0.0,
        width: 0.90,
        fill: 0.95,
        load: 14.0,
        drag: 0.40,
        damping: 0.14,
    },
];

struct Stand {
    /// Sway of the tree's top in metres for a unit modal coordinate.
    top: [f64; 2],
    /// The first mode's shape at even heights, scaled to 1 at the top.
    shape: [f64; 5],
    hertz: [f64; 3],
    /// Modal force for each metre per second squared of wind, in the two sway modes and the limbs.
    push: [f64; 3],
    model: ModalAcousticTimeModel,
}

struct Tree {
    stand: usize,
    x: f64,
    z: f64,
    /// Two sway modes and the limbs, along and across the wind.
    state: [[ModalAcousticState; 3]; 2],
    gust: f64,
}

struct Wave {
    along: f64,
    across: f64,
    rate: f64,
    phase: f64,
    size: [f64; 2],
}

pub struct Wind {
    speed: f64,
    time: f64,
    owed: f64,
    waves: Vec<Wave>,
    stands: Vec<(usize, i64, Stand)>,
    trees: Vec<Tree>,
}

/// The crown's silhouette: its width at a height, as a share of its greatest width.
fn crown(kind: usize, up: f64) -> f64 {
    let s = &SPECIES[kind];
    let u = ((up - s.base) / (1.0 - s.base)).clamp(0.0, 1.0);
    if up < s.base {
        return 0.0;
    }
    match kind {
        3 | 5 => (1.0 - u).powf(0.85),
        4 => (1.0 - u).powf(0.6) * (0.55 + 0.45 * (u * 3.0).min(1.0)),
        2 => (PI * (u * 0.62 + 0.30)).sin().max(0.0),
        _ => (PI * (u * 0.86 + 0.09)).sin().max(0.0).powf(0.6),
    }
}

/// Bending modes of one tree: Hermite beam elements up a trunk that tapers to a tenth, with the
/// crown's wood and leaves lumped where they grow.
fn stand(kind: usize, height: f64) -> Result<Stand, Fault> {
    let s = SPECIES
        .get(kind)
        .ok_or_else(|| Fault::new("no such species"))?;
    if !(0.3..=60.0).contains(&height) {
        return Err(Fault::new(&format!("no {} is {height} m tall", s.name)));
    }
    // The foot turns with the root plate but does not move, so it has one unknown and every other
    // node two.
    let n = 2 * PARTS + 1;
    let (mut k, mut m) = (vec![0.0; n * n], vec![0.0; n * n]);
    let l = height / PARTS as f64;
    let foot = s.slender * height * 1.18;
    // The trunk's own wood runs out into the limbs above the crown's base.
    let diameter = |up: f64| foot * (1.0 - 0.9 * up.powf(1.15));
    for e in 0..PARTS {
        let up = (e as f64 + 0.5) / PARTS as f64;
        let d = diameter(up);
        let (ei, area) = (s.stiffness * PI * d.powi(4) / 64.0, PI * d * d / 4.0);
        let leaves = s.load * s.width * height * crown(kind, up);
        let c = ei / l.powi(3);
        let rho = (s.density * area + leaves) * l / 420.0;
        let ke = [
            [12.0, 6.0 * l, -12.0, 6.0 * l],
            [6.0 * l, 4.0 * l * l, -6.0 * l, 2.0 * l * l],
            [-12.0, -6.0 * l, 12.0, -6.0 * l],
            [6.0 * l, 2.0 * l * l, -6.0 * l, 4.0 * l * l],
        ];
        let me = [
            [156.0, 22.0 * l, 54.0, -13.0 * l],
            [22.0 * l, 4.0 * l * l, 13.0 * l, -3.0 * l * l],
            [54.0, 13.0 * l, 156.0, -22.0 * l],
            [-13.0 * l, -3.0 * l * l, -22.0 * l, 4.0 * l * l],
        ];
        for (i, (kr, mr)) in ke.iter().zip(&me).enumerate() {
            for (j, (kv, mv)) in kr.iter().zip(mr).enumerate() {
                let (Some(a), Some(b)) = ((2 * e + i).checked_sub(1), (2 * e + j).checked_sub(1))
                else {
                    continue;
                };
                k[a * n + b] += c * kv;
                m[a * n + b] += rho * mv;
            }
        }
    }
    k[0] += ROOTS * (s.slender * height).powi(2);
    let modes = eigh_gen_dense(&k, &m, n)?;
    let mut hertz = [0.0; 3];
    let mut top = [0.0; 2];
    let mut push = [0.0; 3];
    let mut shape = [0.0; 5];
    for (which, mode) in modes.iter().take(2).enumerate() {
        let end = mode.phi[n - 2];
        let sign = end.signum();
        hertz[which] = mode.lambda.max(0.0).sqrt() / TAU;
        top[which] = end * sign;
        for node in 1..=PARTS {
            let up = node as f64 / PARTS as f64;
            let area = s.width * height * crown(kind, up - 0.5 / PARTS as f64) * s.fill * l;
            push[which] += 0.5
                * AIR
                * s.drag
                * area
                * profile(up * height, height)
                * mode.phi[2 * node - 1]
                * sign;
        }
        if which == 0 {
            for (i, v) in shape.iter_mut().enumerate().skip(1) {
                *v = mode.phi[2 * (i * PARTS / 4) - 1] / end;
            }
        }
    }
    // A limb is a cantilever of the same wood: reaching out most of the crown's half width, stout for its length.
    let limb = 0.42 * s.width * height;
    let thick = limb * 0.022;
    let bare = 3.516 / TAU * (s.stiffness / s.density).sqrt() * (thick / 4.0) / (limb * limb);
    hertz[2] = (bare * 0.62).clamp(0.6, 6.0);
    push[2] = 1.0;
    let mode = |f: f64, z: f64| ModalAcousticMode {
        angular_frequency_rad_s: TAU * f,
        damping_ratio: z,
        pressure_per_modal_velocity: C64::ZERO,
    };
    let budget = ModalAcousticTimeBudget {
        nyquist_guard_fraction: 0.9,
        maximum_abs_displacement_m_sqrt_kg: 1.0e6,
        maximum_abs_velocity_m_sqrt_kg_per_s: 1.0e6,
        maximum_total_energy_j: 1.0e12,
        maximum_abs_pressure_pa: 1.0e7,
    };
    let bank = vec![
        mode(hertz[0], s.damping),
        mode(hertz[1].min(24.0), s.damping),
        mode(hertz[2], s.damping * 1.6),
    ];
    let model = ModalAcousticTimeModel::try_new(RATE, bank, budget)?;
    Ok(Stand {
        top,
        shape,
        hertz,
        push,
        model,
    })
}

/// The mean wind at a height over its value at the reference height: the log law, squared because
/// drag goes with the square.
fn profile(z: f64, reference: f64) -> f64 {
    let law = |h: f64| (h.max(1.6 * ROUGHNESS) / ROUGHNESS).ln();
    (law(z) / law(reference.max(2.0))).powi(2)
}

impl Wind {
    pub fn new(trees: &[f64], speed: f64, seed: u32) -> Result<Self, Fault> {
        if trees.is_empty() || !trees.len().is_multiple_of(4) || !(0.1..=40.0).contains(&speed) {
            return Err(Fault::new(
                "plant needs four numbers for each tree and a wind",
            ));
        }
        let mut random = f64::from(seed) * 0.618_034 + 0.137;
        let mut next = || {
            random = (random * 997.0 + 0.379).fract();
            random
        };
        // Kaimal's spectrum at ten metres, cut into waves of equal width on a log scale.
        let friction = 0.4 * speed / (10.0 / ROUGHNESS).ln();
        let (low, high) = (0.008_f64, 1.6_f64);
        let ratio = (high / low).powf(1.0 / WAVES as f64);
        let waves = (0..WAVES)
            .map(|i| {
                let n = low * ratio.powf(i as f64 + 0.2 + 0.6 * next());
                let f = n * 10.0 / speed;
                let share = ratio.ln() * friction * friction;
                let along = 105.0 * f / (1.0 + 33.0 * f).powf(5.0 / 3.0) * share;
                let side = 17.0 * f / (1.0 + 9.5 * f).powf(5.0 / 3.0) * share;
                let k = TAU * n / speed;
                Wave {
                    along: k,
                    across: k * (next() - 0.5) * 1.6,
                    rate: TAU * n,
                    phase: TAU * next(),
                    size: [(2.0 * along).sqrt(), (2.0 * side).sqrt()],
                }
            })
            .collect();
        let mut wind = Self {
            speed,
            time: 0.0,
            owed: 0.0,
            waves,
            stands: Vec::new(),
            trees: Vec::new(),
        };
        for t in trees.as_chunks::<4>().0 {
            let kind = t[0] as usize;
            // Trees of one species within half a metre of the same height share their modes.
            let size = (t[1] * 2.0).round() as i64;
            let stand = match wind
                .stands
                .iter()
                .position(|(a, b, _)| *a == kind && *b == size)
            {
                Some(i) => i,
                None => {
                    wind.stands
                        .push((kind, size, stand(kind, (size as f64 / 2.0).max(0.5))?));
                    wind.stands.len() - 1
                }
            };
            wind.trees.push(Tree {
                stand,
                x: t[2],
                z: t[3],
                state: [[ModalAcousticState::default(); 3]; 2],
                gust: speed,
            });
        }
        // Let the sway settle into the wind before anyone looks.
        for _ in 0..900 {
            wind.tick();
        }
        Ok(wind)
    }

    fn tick(&mut self) {
        let dt = 1.0 / f64::from(RATE);
        self.time += dt;
        for tree in &mut self.trees {
            let (mut u, mut v) = (self.speed, 0.0);
            for w in &self.waves {
                // Turbulence is carried past the trees at the mean speed (Taylor's hypothesis).
                let a = w.rate * self.time - w.along * tree.x - w.across * tree.z + w.phase;
                u += w.size[0] * a.cos();
                v += w.size[1] * a.sin();
            }
            tree.gust = u.hypot(v);
            let stand = &self.stands[tree.stand].2;
            for (axis, blow) in [u, v].into_iter().enumerate() {
                let state = &mut tree.state[axis];
                let sway = stand.top[0] * state[0].velocity_m_sqrt_kg_per_s;
                let past = blow - 0.7 * sway;
                let force = past * (past.hypot(if axis == 0 { v } else { u }));
                for (i, s) in state.iter_mut().enumerate() {
                    *s = stand
                        .model
                        .advance_exact_zoh_step(i, *s, stand.push[i] * force);
                }
            }
        }
    }

    pub fn advance(&mut self, dt: f64) -> Result<(), Fault> {
        self.owed += dt;
        let step = 1.0 / f64::from(RATE);
        while self.owed >= step {
            self.owed -= step;
            self.tick();
        }
        if self
            .trees
            .iter()
            .any(|t| !t.gust.is_finite() || !t.state[0][0].displacement_m_sqrt_kg.is_finite())
        {
            return Err(Fault::new("the wind blew up"));
        }
        Ok(())
    }

    /// For each kind of stand: species, height, three frequencies, and the first mode at quarter heights.
    pub fn spec(&self) -> Vec<f64> {
        self.stands
            .iter()
            .flat_map(|(kind, size, s)| {
                [*kind as f64, *size as f64 / 2.0]
                    .into_iter()
                    .chain(s.hertz)
                    .chain(s.shape)
            })
            .collect()
    }

    /// `sway x, sway z` of each tree's top in metres, how far its limbs are bent as a share of the
    /// mean, and the gust in metres per second.
    pub fn read(&self, out: &mut Vec<f64>) {
        for t in &self.trees {
            let stand = &self.stands[t.stand].2;
            let sway = |axis: usize| {
                (0..2)
                    .map(|i| stand.top[i] * t.state[axis][i].displacement_m_sqrt_kg)
                    .sum::<f64>()
            };
            let still = (TAU * stand.hertz[2]).powi(2) / (self.speed * self.speed);
            out.extend([
                sway(0),
                sway(1),
                t.state[0][2].displacement_m_sqrt_kg * still,
                t.gust,
            ]);
        }
    }

    #[cfg(test)]
    pub fn hertz(kind: usize, height: f64) -> Result<[f64; 3], Fault> {
        Ok(stand(kind, height)?.hertz)
    }
}
