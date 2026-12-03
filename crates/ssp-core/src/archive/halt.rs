use std::cell::RefCell;
use std::io::{self, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const HALTED: &str = "the day's open was stopped";

thread_local! {
    static HALT: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

struct Restored(Option<Arc<AtomicBool>>);

impl Drop for Restored {
    fn drop(&mut self) {
        let before = self.0.take();
        HALT.with(|held| held.replace(before));
    }
}

pub fn within<T>(halt: Arc<AtomicBool>, work: impl FnOnce() -> T) -> T {
    let _restored = Restored(HALT.with(|held| held.replace(Some(halt))));
    work()
}

pub fn halted() -> bool {
    HALT.with(|held| {
        held.borrow()
            .as_ref()
            .is_some_and(|halt| halt.load(Ordering::Relaxed))
    })
}

#[derive(Debug)]
pub struct Halting<R>(pub R);

impl<R: Read> Read for Halting<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if halted() {
            return Err(io::Error::other(HALTED));
        }
        self.0.read(buf)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/halt.rs"]
mod tests;
