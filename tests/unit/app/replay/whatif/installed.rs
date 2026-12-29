use super::*;
use crate::replay::whatif::whatif_days::{LATER, RUNNING, RUNNING_EXPIRY};
use crate::replay::whatif::whatif_world::{DAY, EXPIRY, World, holidays};
use ssp_core::exchange::Exchange;
use ssp_core::tables::Segment;
use std::sync::{Mutex, PoisonError, Weak};
use time::macros::{date, time};

pub(crate) struct Ready {
    pub(crate) world: World,
    pub(crate) installed: Arc<Installed>,
}

pub(crate) fn rows() -> Rows {
    let row = |segment, close, effective_from| SessionRow {
        id: 1,
        exchange: Exchange::Nse,
        segment,
        open: time!(9:15),
        close,
        expiring_index_close: None,
        effective_from,
        verified: true,
        on_date: None,
    };
    let (first, auctions) = (date!(2020 - 01 - 01), date!(2026 - 08 - 03));
    Rows {
        sessions: vec![
            row(Segment::Fo, time!(15:30), first),
            row(Segment::Cm, time!(15:30), first),
            row(Segment::Fo, time!(15:40), auctions),
            row(Segment::Cm, time!(15:15), auctions),
        ],
        rates: vec![RiskFreeRateRow {
            id: 1,
            effective_from: first,
            rate_ppb: 60_000_000,
        }],
        holidays: holidays(),
        events: entries(),
    }
}

fn entries() -> Vec<Entry> {
    let of = |date, kind: &str, words: &str, underlying: Option<&str>| Entry {
        date,
        kind: kind.to_string(),
        description: words.to_string(),
        underlying: underlying.map(str::to_string),
    };
    vec![
        of(
            date!(2026 - 02 - 06),
            "policy",
            "RBI policy decision, 10:00",
            None,
        ),
        of(
            date!(2026 - 06 - 05),
            "policy",
            "RBI policy decision, 10:00",
            None,
        ),
        of(DAY, "policy", "a made-up decision, 15:05", None),
        of(DAY, "budget", "of another index", Some("BANKNIFTY")),
        of(DAY, "results", "no event of its own kind", None),
    ]
}

pub(crate) fn folders(world: &World) -> Folders {
    Folders {
        whatif: world.folder(),
        candles: world.candles(),
        recorder: Some(world.archive()),
    }
}

impl Ready {
    pub(crate) fn new(world: World) -> Self {
        let installed = Installed::read(&folders(&world), &rows()).unwrap();
        Self {
            world,
            installed: Arc::new(installed),
        }
    }

    pub(crate) fn shared() -> Arc<Self> {
        static HELD: Mutex<Weak<Ready>> = Mutex::new(Weak::new());
        Self::held(&HELD, World::new)
    }

    pub(crate) fn following() -> Arc<Self> {
        static HELD: Mutex<Weak<Ready>> = Mutex::new(Weak::new());
        Self::held(&HELD, || World::running(RUNNING, RUNNING_EXPIRY))
    }

    fn held(held: &Mutex<Weak<Ready>>, world: impl FnOnce() -> World) -> Arc<Self> {
        let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(ready) = held.upgrade() {
            return ready;
        }
        let ready = Arc::new(Self::new(world()));
        *held = Arc::downgrade(&ready);
        ready
    }

    pub(crate) fn start(&self) -> Arc<Start> {
        Arc::new(self.installed.start(&rows(), DAY, EXPIRY).unwrap())
    }

    pub(crate) fn start_running(&self) -> Arc<Start> {
        let start = self.installed.start(&rows(), RUNNING, RUNNING_EXPIRY);
        Arc::new(start.unwrap())
    }
}

#[test]
fn what_is_installed_starts_a_free_day_and_names_why_another_does_not() {
    let ready = Ready::shared();
    let start = ready.start();
    assert_eq!((start.day.date, start.day.days_left), (DAY, 2));
    let refused = |date| {
        ready
            .installed
            .start(&rows(), date, date)
            .unwrap_err()
            .name()
    };
    assert_eq!(refused(date!(2024 - 06 - 04)), "locked");
    for shut in [date!(2026 - 10 - 26), date!(2026 - 12 - 21)] {
        assert_eq!(refused(shut), "locked", "{shut}");
    }
    for named in [date!(2026 - 10 - 27), date!(2026 - 12 - 22)] {
        assert_eq!(refused(named), "unread", "{named}");
    }
    assert_eq!(refused(date!(2023 - 03 - 16)), "before_the_rule");
    assert_eq!(refused(date!(2025 - 03 - 13)), "unread");
}

#[test]
fn a_day_that_runs_or_ran_live_starts_without_any_option_of_the_days_before_it() {
    let ready = Ready::following();
    let start = ready.start_running();
    assert_eq!((start.day.date, start.day.days_left), (RUNNING, 1));
    let evening = date!(2026 - 12 - 24);
    assert_eq!(start.pivots.as_ref().unwrap().session, evening);
    assert!(!ready.world.candles().join("1MIN/CHAIN").exists());
    let (installed, rows) = (&ready.installed, rows());
    for locked in [evening, date!(2026 - 09 - 01), date!(2024 - 06 - 04)] {
        let refused = installed.start(&rows, locked, RUNNING_EXPIRY);
        assert_eq!(refused.unwrap_err(), NoStart::Locked(locked));
    }
    let ground = installed.as_it_stands(&rows).unwrap();
    let refuses = |date| installed.refuses(&ground, date);
    assert_eq!(refuses(RUNNING), None, "its own candles come later");
    assert_eq!(
        refuses(RUNNING_EXPIRY),
        Some("unread"),
        "its evening is not held"
    );
    assert_eq!(refuses(evening), Some("locked"));
    let ready = Ready::new(World::after_the_lock());
    let ground = ready.installed.as_it_stands(&rows).unwrap();
    for (date, expiry) in LATER {
        assert_eq!(ready.installed.refuses(&ground, date), None);
        let start = ready.installed.start(&rows, date, expiry).unwrap();
        assert!(start.behind.knows_lately(), "{date}");
    }
}

#[test]
fn a_live_morning_starts_from_the_recorder_s_evening_until_the_candles_have_come() {
    let world = World::after_the_lock();
    let [(evening, _), (date, expiry), ..] = LATER;
    let file = format!("1MIN/INDEX/NSE/NIFTY/{}/{evening}.bin.zst", evening.year());
    let (file, away) = (world.candles().join(file), world.path().join("away"));
    let ready = Ready::new(world);
    let start = || ready.installed.start(&rows(), date, expiry);
    assert_eq!(start().unwrap().recorded_evening, None);
    std::fs::rename(&file, &away).unwrap();
    let by_the_recorder = start().unwrap();
    assert_eq!(by_the_recorder.recorded_evening, Some(evening));
    assert_eq!(by_the_recorder.pivots.unwrap().session, evening);
    std::fs::rename(&away, &file).unwrap();
    assert_eq!(start().unwrap().recorded_evening, None);
}

#[test]
fn a_part_that_is_not_there_is_named_and_nothing_is_installed() {
    let ready = Ready::shared();
    let empty = tempfile::tempdir().unwrap();
    let at = |whatif: PathBuf| {
        let folders = Folders {
            whatif,
            ..folders(&ready.world)
        };
        Installed::read(&folders, &rows()).unwrap_err()
    };
    assert!(at(empty.path().to_path_buf()).contains("rule.json"));
    std::fs::copy(ready.world.rule(), empty.path().join("rule.json")).unwrap();
    let why = at(empty.path().to_path_buf());
    assert!(why.contains("minutes/NIFTY"), "{why}");
}

#[test]
fn a_table_of_spreads_may_be_missing_and_one_that_cannot_be_read_is_said() {
    let ready = Ready::shared();
    let held = ready.installed.spreads.as_ref().unwrap();
    assert_eq!(held.fast_days, [2, 3]);
    let folder = tempfile::tempdir().unwrap();
    let copied = |name: &str| {
        let to = folder.path().join(name);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(ready.world.folder().join(name), to).unwrap();
    };
    copied("rule.json");
    for year in std::fs::read_dir(ready.world.table()).unwrap() {
        let year = year.unwrap().file_name().into_string().unwrap();
        copied(&format!("minutes/NIFTY/{year}"));
    }
    let read = || {
        let folders = Folders {
            whatif: folder.path().to_path_buf(),
            ..folders(&ready.world)
        };
        Installed::read(&folders, &rows())
    };
    assert_eq!(read().unwrap().spreads, None);
    std::fs::write(folder.path().join("spreads.json"), "{}").unwrap();
    let why = read().unwrap_err();
    assert!(why.contains("spreads.json"), "{why}");
}

#[tokio::test]
async fn a_caller_waits_for_the_reading_and_learns_when_there_is_no_rule() {
    assert!(WhatIf::absent().desk().await.is_none());
    let ready = Ready::shared();
    let reading = WhatIf::reading(folders(&ready.world), rows());
    let desk = reading.desk().await.unwrap();
    assert_eq!(desk.installed.rule.made_on, "NIFTY");
    let nowhere = Folders {
        whatif: ready.world.path().join("nowhere"),
        ..folders(&ready.world)
    };
    assert!(WhatIf::reading(nowhere, rows()).desk().await.is_none());
}
