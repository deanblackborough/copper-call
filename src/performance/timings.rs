// How long each part of the window takes to draw.

use std::time::Duration;

/// A part of the window that is timed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TopBar,
    History,
    Request,
    // The response is timed apart for each thing it can show, to compare them.
    ResponseRaw,
    ResponseTidy,
    ResponseJson,
    ResponseHeaders,
    ResponseDetails,
    // All of the above, and then putting it on the screen.
    WholeRedraw,
}

impl Part {
    // Every part, in the order they are listed. `Self` means `Part`.
    pub const ALL: [Self; 9] = [
        Self::TopBar,
        Self::History,
        Self::Request,
        Self::ResponseRaw,
        Self::ResponseTidy,
        Self::ResponseJson,
        Self::ResponseHeaders,
        Self::ResponseDetails,
        Self::WholeRedraw,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::TopBar => "Top bar",
            Self::History => "History",
            Self::Request => "Request",
            Self::ResponseRaw => "Response, Raw",
            Self::ResponseTidy => "Response, Tidy",
            Self::ResponseJson => "Response, JSON",
            Self::ResponseHeaders => "Response, Headers",
            Self::ResponseDetails => "Response, Details",
            Self::WholeRedraw => "Whole redraw",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Timing {
    pub last: Duration,
    pub slowest: Duration,
}

#[derive(Default)]
pub struct Timings {
    // One place for each part. `None` until it has been drawn.
    parts: [Option<Timing>; Part::ALL.len()],
}

impl Timings {
    /// Notes how long `part` has just taken.
    pub fn note(&mut self, part: Part, took: Duration) {
        // A case of an `enum` is a number underneath, counting from 0 in the order
        // written, so it can be used as the position in the array.
        let timing: &mut Timing = self.parts[part as usize].get_or_insert_default();
        timing.last = took;
        timing.slowest = timing.slowest.max(took);
    }

    pub fn get(&self, part: Part) -> Option<Timing> {
        self.parts[part as usize]
    }

    /// Starts the slowest times afresh, from the latest ones.
    pub fn forget_slowest(&mut self) {
        // `flatten` skips the parts that are `None`.
        for timing in self.parts.iter_mut().flatten() {
            timing.slowest = timing.last;
        }
    }
}
