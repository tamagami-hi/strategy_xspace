use super::input::RunError;

pub(super) fn each<T: Send>(
    items: &mut [T],
    threads: usize,
    work: impl Fn(&mut T) -> Result<(), RunError> + Sync,
) -> Result<(), RunError> {
    if threads <= 1 || items.len() <= 1 {
        return items.iter_mut().try_for_each(work);
    }
    let size = items.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let work = &work;
        let handles: Vec<_> = items
            .chunks_mut(size)
            .map(|chunk| scope.spawn(move || chunk.iter_mut().try_for_each(work)))
            .collect();
        handles.into_iter().try_for_each(|handle| {
            handle
                .join()
                .unwrap_or_else(|_| Err(RunError::Unsupported("a trial's thread panicked".into())))
        })
    })
}
