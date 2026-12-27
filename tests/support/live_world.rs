use super::whatif_days::RUNNING as DAY;
use super::whatif_world::{ends_on, open_of};
use ssp_core::archive::layout::Underlying;
use ssp_core::live::day::RunningDay;
use ssp_core::live::recorder::{Asked, Recorder};
use std::path::Path;

pub const LAST_OF_THE_OPTIONS: u64 = 385;

pub fn ends(minute: u64) -> u64 {
    ends_on(DAY, minute)
}

pub fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

pub fn recorded(archive: &Path) -> Vec<RunningDay> {
    let running = tempfile::tempdir().unwrap();
    let folder = running.path().join("INDICES/NIFTY");
    std::fs::create_dir_all(&folder).unwrap();
    let held = std::fs::File::open(archive.join(format!("INDICES/NIFTY/{DAY}.bin.zst"))).unwrap();
    let raw = zstd::decode_all(held).unwrap();
    std::fs::write(folder.join(format!("{DAY}.bin")), raw).unwrap();
    let open = open_of(DAY);
    let close = open + LAST_OF_THE_OPTIONS * 60;
    let asked = Asked {
        underlying: nifty(),
        date: DAY,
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
