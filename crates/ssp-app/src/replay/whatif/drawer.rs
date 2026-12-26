use crate::replay::whatif::engine;
use crate::replay::whatif::installed::Installed;
use crate::replay::whatif::shelf::{Job, Shelf, Work};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use uuid::Uuid;

const NOT_DRAWN: &str = "not_drawn";

struct Place {
    id: Uuid,
    shelf: Weak<Shelf>,
    served: u64,
}

#[derive(Default)]
struct Places {
    held: Vec<Place>,
    at_work: Option<Uuid>,
    turns: u64,
    closed: bool,
}

#[derive(Default)]
pub struct Drawer {
    places: Mutex<Places>,
    wake: Condvar,
}

impl Places {
    fn next(&mut self) -> Option<(Arc<Shelf>, Job)> {
        self.held.retain(|place| place.shelf.strong_count() > 0);
        self.held.sort_by_key(|place| place.served);
        for is_idle in [false, true] {
            for place in &mut self.held {
                let shelf = place.shelf.upgrade();
                let found = shelf.and_then(|shelf| Some((shelf.work(is_idle)?, shelf)));
                if let Some((job, shelf)) = found {
                    self.turns += 1;
                    place.served = self.turns;
                    self.at_work = Some(place.id);
                    return Some((shelf, job));
                }
            }
        }
        None
    }
}

fn caught<T>(work: impl FnOnce() -> T) -> Option<T> {
    let done = catch_unwind(AssertUnwindSafe(work));
    if done.is_err() {
        tracing::error!("what if: a picture was not drawn, its drawing panicked");
    }
    done.ok()
}

fn serve(installed: &Installed, shelf: &Shelf, job: Job) {
    let Job { setting, work } = job;
    match work {
        Work::Draw(known, in_view) => {
            let second = known.second();
            let drawn = caught(|| {
                let picture = engine::draw(installed, &setting, known);
                let picture = picture.map_err(|why| (why.name(), why.to_string()))?;
                let charts = engine::charts(installed, &setting, &picture, &in_view);
                Ok((picture, charts))
            });
            let failed = || Err((NOT_DRAWN, "the picture could not be drawn".to_string()));
            shelf.drawn((&setting, second), drawn.unwrap_or_else(failed));
        }
        Work::Chart(shown, asked) => {
            let charts = caught(|| engine::charts(installed, &setting, &shown.picture, &asked));
            let failed = || asked.iter().map(|of| (*of, Err(NOT_DRAWN))).collect();
            shelf.charted(shown.version, charts.unwrap_or_else(failed));
        }
        Work::Trace(known) => {
            let edges = caught(|| engine::trace(installed, &setting, &known));
            shelf.traced(&setting, known.second(), edges.flatten());
        }
    }
}

impl Drawer {
    fn lock(&self) -> MutexGuard<'_, Places> {
        self.places.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn add(&self, id: Uuid, shelf: &Arc<Shelf>) {
        let mut places = self.lock();
        places.held.retain(|place| place.id != id);
        places.held.push(Place {
            id,
            shelf: Arc::downgrade(shelf),
            served: 0,
        });
        self.wake.notify_one();
    }

    pub fn wake(&self) {
        let _places = self.lock();
        self.wake.notify_one();
    }

    pub fn is_at_another(&self, id: Uuid) -> bool {
        self.lock().at_work.is_some_and(|other| other != id)
    }

    pub fn close(&self) {
        self.lock().closed = true;
        self.wake.notify_one();
    }

    fn next(&self) -> Option<(Arc<Shelf>, Job)> {
        let mut places = self.lock();
        places.at_work = None;
        while !places.closed {
            if let Some(found) = places.next() {
                return Some(found);
            }
            places = self
                .wake
                .wait(places)
                .unwrap_or_else(PoisonError::into_inner);
        }
        None
    }

    pub fn work(&self, installed: &Installed) {
        while let Some((shelf, job)) = self.next() {
            serve(installed, &shelf, job);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/whatif/drawer.rs"]
mod tests;
