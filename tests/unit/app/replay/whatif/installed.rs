use super::*;
use crate::replay::whatif::whatif_days::{LATER, RUNNING, RUNNING_EXPIRY};
use crate::replay::whatif::whatif_world::{DAY, EXPIRY, World, dates_to, holidays, past_rows};
use ssp_core::exchange::Exchange;
use ssp_core::tables::Segment;
use ssp_core::whatif::past_file::add_days;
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
    let no_rule = at(empty.path().to_path_buf());
    assert_eq!(no_rule.name(), "no_rule");
    assert!(no_rule.to_string().contains("rule.json"), "{no_rule}");
    std::fs::copy(ready.world.rule(), empty.path().join("rule.json")).unwrap();
    let why = at(empty.path().to_path_buf());
    assert_eq!(why.name(), "no_past");
    assert!(why.to_string().contains("minutes/NIFTY"), "{why}");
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
    let why = read().unwrap_err().to_string();
    assert!(why.contains("spreads.json"), "{why}");
}

#[tokio::test]
async fn a_caller_waits_for_the_reading_and_learns_when_there_is_no_rule() {
    assert!(WhatIf::absent().desk().await.is_err());
    let ready = Ready::shared();
    let reading = WhatIf::reading(folders(&ready.world), rows());
    let desk = reading.desk().await.unwrap();
    assert_eq!(desk.installed.rule.made_on, "NIFTY");
    let nowhere = Folders {
        whatif: ready.world.path().join("nowhere"),
        ..folders(&ready.world)
    };
    assert!(WhatIf::reading(nowhere, rows()).desk().await.is_err());
}

#[tokio::test]
async fn a_new_day_of_the_table_is_lent_to_the_next_caller_and_a_table_that_fails_takes_nothing() {
    let world = World::new();
    let what_if = WhatIf::reading(folders(&world), rows());
    let before = what_if.desk().await.unwrap();
    let held = |desk: &Desk| desk.installed.table.days_before(Date::MAX).count();
    let days = dates_to(DAY).into_iter().map(|date| (date, date));
    let days: Vec<(Date, Date)> = days.collect();
    let read = |date: &Date| Ok((past_rows(*date), Default::default()));
    let added = add_days(&world.table(), &days, |_| false, 1, read).unwrap();
    assert_eq!(added.added.len(), 1);
    what_if.read_again(rows()).await.unwrap();
    let after = what_if.desk().await.unwrap();
    assert_eq!(held(&after), held(&before) + 1);
    std::fs::write(world.rule(), b"{").unwrap();
    assert!(what_if.read_again(rows()).await.is_err());
    assert!(Arc::ptr_eq(&what_if.desk().await.unwrap(), &after));
    let absent = WhatIf::absent();
    absent.read_again(rows()).await.unwrap();
    assert!(absent.desk().await.is_err() && !absent.is_set_up());
}

#[tokio::test]
async fn a_table_that_comes_later_is_taken_without_a_new_start() {
    let world = World::new();
    let away = world.path().join("away");
    std::fs::rename(world.table(), &away).unwrap();
    let what_if = WhatIf::reading(folders(&world), rows());
    let why = what_if.desk().await.err().unwrap();
    assert_eq!((why.name(), what_if.is_set_up()), ("no_past", true));
    std::fs::rename(&away, world.table()).unwrap();
    what_if.read_again(rows()).await.unwrap();
    assert!(matches!(what_if.standing(), Standing::Installed(_)));
}
