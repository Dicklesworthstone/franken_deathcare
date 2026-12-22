//! The machines and trees of the website's 3D scenes. FrankenSim supplies the mechanics: gear
//! geometry and machine elements (`fs-machine`), articulated-body dynamics (`fs-mbd`) and exact
//! modal stepping (`fs-modal`). The page draws what these return and decides nothing about motion.

mod axis;
mod cooler;
mod gears;
mod hoist;
mod lowering;
mod van;
mod wind;

use std::fmt::Debug;

/// What went wrong, in words.
#[derive(Debug, Clone)]
pub struct Fault(String);

impl Fault {
    #[must_use]
    pub fn new(words: &str) -> Self {
        Self(words.to_owned())
    }
}

impl<E: Debug + std::error::Error> From<E> for Fault {
    fn from(e: E) -> Self {
        Self(e.to_string())
    }
}

/// A machine the page can watch and work.
trait Machine {
    /// The names of what [`Machine::read`] writes, in order.
    const FIELDS: &'static [&'static str];
    /// Sizes and ratios that never change, by name.
    fn spec(&self) -> Result<Vec<(&'static str, f64)>, Fault>;
    fn act(&mut self, input: &str, value: f64) -> Result<(), Fault>;
    /// Gives a machine that travels the corners of its road, as x, z pairs.
    fn course(&mut self, _numbers: &[f64]) -> Result<(), Fault> {
        Err(Fault::new("this machine stays where it is"))
    }
    fn advance(&mut self, dt: f64) -> Result<(), Fault>;
    fn read(&self, out: &mut Vec<f64>);
}

/// Runs a frame's worth of fixed steps.
fn substeps(dt: f64, mut step: impl FnMut(f64) -> Result<(), Fault>) -> Result<(), Fault> {
    let count = (dt / axis::STEP).round().max(1.0);
    for _ in 0..count as usize {
        step(dt / count)?;
    }
    Ok(())
}

enum Running {
    Hoist(Box<hoist::Hoist>),
    Lowering(Box<lowering::Lowering>),
    Cooler(Box<cooler::Cooler>),
    Van(Box<van::Van>),
}

macro_rules! each {
    ($running:expr, $m:ident => $body:expr) => {
        match $running {
            Running::Hoist($m) => $body,
            Running::Lowering($m) => $body,
            Running::Cooler($m) => $body,
            Running::Van($m) => $body,
        }
    };
}

fn build(kind: &str) -> Result<Running, Fault> {
    Ok(match kind {
        "hoist" => Running::Hoist(Box::new(hoist::Hoist::new()?)),
        "lowering" => Running::Lowering(Box::new(lowering::Lowering::new()?)),
        "cooler" => Running::Cooler(Box::new(cooler::Cooler::new(2)?)),
        "small cooler" => Running::Cooler(Box::new(cooler::Cooler::new(1)?)),
        "van" => Running::Van(Box::new(van::Van::new()?)),
        other => return Err(Fault::new(&format!("no machine is called '{other}'"))),
    })
}

fn fields<M: Machine>(_: &M) -> String {
    M::FIELDS.join(" ")
}

/// The exports. The page writes words into `text`, calls one of these, and reads words back from
/// `text` and numbers from `numbers`. A negative answer means the words are an error.
#[allow(unsafe_code)]
mod exports {
    use super::{Fault, Machine, Running, build, fields, gears, wind};
    use std::cell::RefCell;

    #[derive(Default)]
    struct Desk {
        text: Vec<u8>,
        numbers: Vec<f64>,
        machines: Vec<Running>,
        winds: Vec<wind::Wind>,
    }
    thread_local! {
        static DESK: RefCell<Desk> = RefCell::new(Desk::default());
    }

    fn answer(work: impl FnOnce(&mut Desk) -> Result<usize, Fault>) -> i32 {
        DESK.with_borrow_mut(|desk| match work(desk) {
            Ok(n) => i32::try_from(n).unwrap_or(i32::MAX),
            Err(Fault(words)) => {
                desk.text = words.into_bytes();
                -1
            }
        })
    }
    fn words(desk: &Desk) -> String {
        String::from_utf8_lossy(&desk.text).into_owned()
    }

    /// Makes room for `len` bytes of text and returns where to write them.
    #[unsafe(no_mangle)]
    pub extern "C" fn write_text(len: usize) -> *mut u8 {
        DESK.with_borrow_mut(|desk| {
            desk.text.clear();
            desk.text.resize(len.min(4096), 0);
            desk.text.as_mut_ptr()
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn text() -> *const u8 {
        DESK.with_borrow(|desk| desk.text.as_ptr())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn text_len() -> usize {
        DESK.with_borrow(|desk| desk.text.len())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn numbers() -> *const f64 {
        DESK.with_borrow(|desk| desk.numbers.as_ptr())
    }
    /// Makes room for `len` numbers and returns where to write them.
    #[unsafe(no_mangle)]
    pub extern "C" fn write_numbers(len: usize) -> *mut f64 {
        DESK.with_borrow_mut(|desk| {
            desk.numbers.clear();
            desk.numbers.resize(len.min(65_536), 0.0);
            desk.numbers.as_mut_ptr()
        })
    }

    /// Builds the machine named in `text`. Answers its number, leaves its sizes in `numbers`, and
    /// in `text` the sizes' names, a newline, and the names of its moving state.
    #[unsafe(no_mangle)]
    pub extern "C" fn create() -> i32 {
        answer(|desk| {
            let machine = build(&words(desk))?;
            let (spec, moving) = each!(&machine, m => (m.spec()?, fields(m.as_ref())));
            let names: Vec<&str> = spec.iter().map(|(name, _)| *name).collect();
            desk.text = format!("{}\n{moving}", names.join(" ")).into_bytes();
            desk.numbers = spec.iter().map(|(_, value)| *value).collect();
            desk.machines.push(machine);
            Ok(desk.machines.len() - 1)
        })
    }
    /// Sets the input named in `text`.
    #[unsafe(no_mangle)]
    pub extern "C" fn act(machine: usize, value: f64) -> i32 {
        answer(|desk| {
            let input = words(desk);
            let m = desk
                .machines
                .get_mut(machine)
                .ok_or_else(|| Fault::new("no such machine"))?;
            each!(m, m => m.act(&input, value))?;
            Ok(0)
        })
    }
    /// Gives a machine the road in `numbers`.
    #[unsafe(no_mangle)]
    pub extern "C" fn course(machine: usize) -> i32 {
        answer(|desk| {
            let Desk {
                machines, numbers, ..
            } = desk;
            let m = machines
                .get_mut(machine)
                .ok_or_else(|| Fault::new("no such machine"))?;
            each!(m, m => m.course(numbers))?;
            Ok(0)
        })
    }
    /// Runs a machine for `dt` seconds (0 only reads it) and leaves its state in `numbers`.
    #[unsafe(no_mangle)]
    pub extern "C" fn step(machine: usize, dt: f64) -> i32 {
        answer(|desk| {
            let m = desk
                .machines
                .get_mut(machine)
                .ok_or_else(|| Fault::new("no such machine"))?;
            if dt > 0.0 {
                each!(m, m => m.advance(dt.min(0.25)))?;
            }
            desk.numbers.clear();
            each!(m, m => m.read(&mut desk.numbers));
            Ok(desk.numbers.len())
        })
    }

    /// One tooth of a spur gear, as x, y pairs. Lengths in metres, the pressure angle is 20 degrees.
    #[unsafe(no_mangle)]
    pub extern "C" fn spur(
        teeth: usize,
        module: f64,
        shift: f64,
        thinning: f64,
        steps: usize,
    ) -> i32 {
        answer(|desk| {
            desk.numbers = gears::outline(
                &gears::spur("drawn", teeth, module, shift, module),
                thinning,
                steps.clamp(2, 64),
            )?;
            Ok(desk.numbers.len())
        })
    }
    /// One tooth of a bevel gear on the unit sphere, as x, y, z triples.
    #[unsafe(no_mangle)]
    pub extern "C" fn bevel(teeth: usize, mate: usize, thinning: f64, steps: usize) -> i32 {
        answer(|desk| {
            desk.numbers = gears::bevel_outline(teeth, mate, thinning, steps.clamp(2, 64))?;
            Ok(desk.numbers.len())
        })
    }
    /// One tooth of a roller-chain sprocket, as x, y pairs.
    #[unsafe(no_mangle)]
    pub extern "C" fn sprocket(teeth: usize, pitch: f64, roller: f64, steps: usize) -> i32 {
        answer(|desk| {
            desk.numbers = gears::sprocket_outline(teeth, pitch, roller, steps.clamp(2, 64))?;
            Ok(desk.numbers.len())
        })
    }

    /// Plants trees in the wind. `numbers` holds, for each tree, its species, height and position:
    /// `species, height, x, z`. Answers the wind's number and leaves each species' numbers behind
    /// (see [`wind::Wind::spec`]).
    #[unsafe(no_mangle)]
    pub extern "C" fn plant(speed: f64, seed: u32) -> i32 {
        answer(|desk| {
            let wind = wind::Wind::new(&desk.numbers, speed, seed)?;
            desk.numbers = wind.spec();
            desk.winds.push(wind);
            Ok(desk.winds.len() - 1)
        })
    }
    /// Blows for `dt` seconds and leaves `sway x, sway z, limb, gust` for each tree.
    #[unsafe(no_mangle)]
    pub extern "C" fn blow(wind: usize, dt: f64) -> i32 {
        answer(|desk| {
            let w = desk
                .winds
                .get_mut(wind)
                .ok_or_else(|| Fault::new("no such wind"))?;
            w.advance(dt.clamp(0.0, 0.25))?;
            desk.numbers.clear();
            w.read(&mut desk.numbers);
            Ok(desk.numbers.len())
        })
    }
}

#[cfg(test)]
mod tests;
