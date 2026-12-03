use super::{ClockError, Opens, panic_text};
use crate::archive::halt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use time::Date;

const STOP_POLL: Duration = Duration::from_millis(10);

#[derive(Debug)]
pub(super) struct Opening<D> {
    pub(super) date: Date,
    halt: Arc<AtomicBool>,
    opened: Receiver<Result<D, ClockError>>,
    thread: Option<JoinHandle<()>>,
}

impl<D: Send + 'static> Opening<D> {
    pub(super) fn start<S: Opens<Day = D>>(source: &Arc<S>, date: Date) -> Self {
        let halt = Arc::new(AtomicBool::new(false));
        let (sender, opened) = mpsc::sync_channel(1);
        let (source, held) = (Arc::clone(source), Arc::clone(&halt));
        let thread = thread::spawn(move || {
            let day = halt::within(held, || source.open(date));
            let _ = sender.send(day);
        });
        Self {
            date,
            halt,
            opened,
            thread: Some(thread),
        }
    }

    pub(super) fn wait(mut self, stop: &AtomicBool) -> Result<D, ClockError> {
        loop {
            match self.opened.recv_timeout(STOP_POLL) {
                Ok(day) => return day,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(ClockError::Prefetch(self.panicked()));
                }
                Err(RecvTimeoutError::Timeout) if stop.load(Ordering::Relaxed) => {
                    return Err(ClockError::Stopped);
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn panicked(&mut self) -> String {
        match self.thread.take().map(JoinHandle::join) {
            Some(Err(payload)) => panic_text(payload.as_ref()),
            _ => "the day's open ended without a day".to_string(),
        }
    }
}

impl<D> Drop for Opening<D> {
    fn drop(&mut self) {
        self.halt.store(true, Ordering::Relaxed);
        if let Some(Err(payload)) = self.thread.take().map(JoinHandle::join) {
            tracing::warn!(
                "the open of {}, no longer wanted, panicked: {}",
                self.date,
                panic_text(payload.as_ref())
            );
        }
    }
}
