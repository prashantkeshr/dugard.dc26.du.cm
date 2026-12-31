//! Keeps measuring, and says so when it is not.
use crate::api::Engine;
use crate::store::Result;

pub const STOPPED: &str = "Measuring stopped. Dhurta Guard is starting it again";

/// Blocks for as long as the measuring session it came from is alive.
pub type Wait<'a> = Box<dyn FnOnce() + 'a>;

/// One life of a measuring session: start it, wait for it to end, record why.
pub fn cycle<'a>(engine: &Engine, start: impl FnOnce() -> Result<Wait<'a>>) {
    match start() {
        Ok(wait) => {
            engine.clear_problem();
            wait();
            engine.set_problem(STOPPED);
        }
        Err(problem) => engine.set_problem(&problem),
    }
}
