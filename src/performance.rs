// What the app costs to run: the memory it holds, and how long it takes to draw.
// Nothing in here draws anything. The parts are in `src/performance/`.
pub mod memory;
pub mod timings;

use self::memory::Holdings;
use self::timings::Timings;

/// Everything the Details tab says about the app itself.
pub struct Performance<'a> {
    pub holdings: Holdings,
    pub timings: &'a Timings,
}
