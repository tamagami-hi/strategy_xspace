use super::whatif_world::{DAY, open_of};
use ssp_core::archive::layout::Underlying;
use ssp_core::live::day::RunningDay;
use ssp_core::live::recorder::{Asked, Recorder};
use std::path::Path;
use time::Date;

pub const LAST_OF_THE_OPTIONS: u64 = 385;

pub fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

pub fn recorded(archive: &Path) -> Vec<RunningDay> {
    let open = open_of(DAY);
    recorded_on(archive, (DAY, open, open + LAST_OF_THE_OPTIONS * 60))
}

pub fn recorded_on(archive: &Path, (date, open, close): (Date, u64, u64)) -> Vec<RunningDay> {
    let running = tempfile::tempdir().unwrap();
    let folder = running.path().join("INDICES/NIFTY");
    std::fs::create_dir_all(&folder).unwrap();
    let held = std::fs::File::open(archive.join(format!("INDICES/NIFTY/{date}.bin.zst"))).unwrap();
    let raw = zstd::decode_all(held).unwrap();
    std::fs::write(folder.join(format!("{date}.bin")), raw).unwrap();
    let asked = Asked {
        underlying: nifty(),
        date,
        open,
        close,
    };
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked);
    let minutes = recorder.read_on(close + 3_600).unwrap();
    let mut day = RunningDay::begun(*recorder.day().unwrap());
    let each = minutes.into_iter().map(|minute| {
        assert!(day.add(minute));
        day.clone()
    });
    each.collect()
}
