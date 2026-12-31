use crate::live_file::{record_frames, record_until};
use crate::whatif_days::{RUNNING as DAY, RUNNING_EXPIRY as EXPIRY};
use crate::whatif_world::World;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use tempfile::TempDir;
use time::Date;

pub(super) struct Disk {
    pub(super) day: Date,
    pub(super) world: Arc<World>,
    folders: TempDir,
}

impl Disk {
    pub(super) fn new() -> Self {
        static HELD: Mutex<Weak<World>> = Mutex::new(Weak::new());
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        let world = held.upgrade();
        let world = world.unwrap_or_else(|| Arc::new(World::running(DAY, EXPIRY)));
        *held = Arc::downgrade(&world);
        Self::of(DAY, world)
    }

    pub(super) fn running(day: Date, expiry: Date) -> Self {
        Self::of(day, Arc::new(World::running(day, expiry)))
    }

    pub(super) fn of(day: Date, world: Arc<World>) -> Self {
        let folders = tempfile::tempdir().unwrap();
        for name in ["running", "archive/INDICES/NIFTY", "data"] {
            std::fs::create_dir_all(folders.path().join(name)).unwrap();
        }
        Self {
            day,
            world,
            folders,
        }
    }

    pub(super) fn at(&self, name: &str) -> PathBuf {
        self.folders.path().join(name)
    }

    pub(super) fn record_until(&self, minute: usize) {
        let from = (self.world.archive(), self.day);
        record_until((&from.0, from.1), &self.at("running"), minute);
    }

    pub(super) fn record_frames_after(&self, minute: usize, frames: usize) {
        let from = (self.world.archive(), self.day);
        let until = (minute, frames);
        record_frames((&from.0, from.1), &self.at("running"), until);
    }

    pub(super) fn archive_the_day(&self) {
        let file = format!("INDICES/NIFTY/{}.bin.zst", self.day);
        let whole = self.world.archive().join(&file);
        std::fs::copy(whole, self.at("archive").join(file)).unwrap();
        std::fs::remove_dir_all(self.at("running/INDICES")).unwrap();
    }
}
