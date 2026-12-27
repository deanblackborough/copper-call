// How much memory the app is using.
//
// An "allocator" hands out memory to everything in the program. Ours passes each
// request on to the system's and keeps a count, so we know how much our own code
// and the libraries it uses are holding at any moment.

use std::alloc::{GlobalAlloc, Layout, System};
// An "atomic" number can be changed by several threads at once without them
// spoiling each other's sums. Replies are read on a thread of their own.
use std::sync::atomic::{AtomicUsize, Ordering};

static IN_USE: AtomicUsize = AtomicUsize::new(0);

/// The bytes held by each piece of data that can grow large.
#[derive(Clone, Copy, Debug, Default)]
pub struct Holdings {
    pub reply_body: usize,
    // The tidied copy, for the Tidy and JSON views.
    pub laid_out_copy: usize,
    // Where each line of that copy starts.
    pub line_positions: usize,
    // Where each wrapped row of the Raw view starts.
    pub row_positions: usize,
    pub request_body: usize,
    pub history: usize,
}

impl Holdings {
    pub fn total(&self) -> usize {
        self.reply_body
            + self.laid_out_copy
            + self.line_positions
            + self.row_positions
            + self.request_body
            + self.history
    }
}

/// The memory macOS counts against the app.
#[derive(Clone, Copy, Debug)]
pub struct Footprint {
    // The "Memory" column in Activity Monitor.
    pub now: usize,
    // The highest it has been since the app started.
    pub highest: usize,
}

/// The system's allocator, with a count. `src/main.rs` puts it in charge.
pub struct Counting;

// `unsafe` marks what the compiler can't check, so we promise it ourselves: here,
// that we hand out memory as an allocator should. We keep the promise by leaving
// all of that to `System`, and only counting.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: what our caller promised us is what `System` asks for.
        let pointer: *mut u8 = unsafe { System.alloc(layout) };
        // A "null" pointer means there was no memory to give.
        if !pointer.is_null() {
            IN_USE.fetch_add(layout.size(), Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as above.
        let pointer: *mut u8 = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            IN_USE.fetch_add(layout.size(), Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: `pointer` came from `System`, with this `layout`.
        unsafe { System.dealloc(pointer, layout) };
        IN_USE.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: as above, and our caller promised `new_size` is a sensible one.
        let moved: *mut u8 = unsafe { System.realloc(pointer, layout, new_size) };
        // If this fails, the old memory is still held.
        if !moved.is_null() {
            IN_USE.fetch_add(new_size, Ordering::Relaxed);
            IN_USE.fetch_sub(layout.size(), Ordering::Relaxed);
        }
        moved
    }
}

/// The bytes the app's code has asked for and not yet given back.
pub fn in_use() -> usize {
    IN_USE.load(Ordering::Relaxed)
}

/// What macOS says the app is using. `None` if it won't say.
// `cfg` leaves code out of the program unless it is being built for macOS.
#[cfg(target_os = "macos")]
pub fn footprint() -> Option<Footprint> {
    // SAFETY: the struct holds only numbers, so all zeros is a valid one.
    let mut usage: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    let process: libc::c_int = std::process::id() as libc::c_int;

    // This is a C function, which Rust can't vouch for. `&raw mut` gives the
    // address of `usage` for it to fill in, and `cast` changes the pointer to the
    // type that the function's declaration happens to ask for.
    // SAFETY: `RUSAGE_INFO_V4` fills a `rusage_info_v4`, which is what it is given.
    let result: libc::c_int =
        unsafe { libc::proc_pid_rusage(process, libc::RUSAGE_INFO_V4, (&raw mut usage).cast()) };

    // As is usual in C, 0 means that it worked.
    (result == 0).then_some(Footprint {
        now: usage.ri_phys_footprint as usize,
        highest: usage.ri_lifetime_max_phys_footprint as usize,
    })
}

#[cfg(not(target_os = "macos"))]
pub fn footprint() -> Option<Footprint> {
    None
}
