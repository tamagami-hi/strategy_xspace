use super::input::RunError;
use crate::clock::panic_text;
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

pub(super) fn caught<T>(work: impl FnOnce() -> Result<T, RunError>) -> Result<T, RunError> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|payload| Err(panicked(payload.as_ref())))
}

pub(super) fn each<T: Send>(
    items: &mut [T],
    threads: usize,
    work: impl Fn(&mut T) -> Result<(), RunError> + Sync,
) -> Result<(), RunError> {
    if threads <= 1 || items.len() <= 1 {
        return caught(|| items.iter_mut().try_for_each(&work));
    }
    let size = items.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let work = &work;
        let handles: Vec<_> = items
            .chunks_mut(size)
            .map(|chunk| scope.spawn(move || chunk.iter_mut().try_for_each(work)))
            .collect();
        let joined: Vec<Result<(), RunError>> = handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|payload| Err(panicked(payload.as_ref())))
            })
            .collect();
        joined.into_iter().collect()
    })
}

fn panicked(payload: &(dyn Any + Send)) -> RunError {
    RunError::Unsupported(format!("the engine panicked: {}", panic_text(payload)))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/threads.rs"]
mod tests;
