use super::*;
use crate::replay::whatif::whatif_world::{DAY, EXPIRY, RUNNING, RUNNING_EXPIRY, World, holidays};
use ssp_core::exchange::Exchange;
use ssp_core::tables::Segment;
use ssp_core::whatif::days::Lock;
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
        let (installed, today) = (&self.installed, (RUNNING, RUNNING));
        let start = installed.start_live(&rows(), today, RUNNING_EXPIRY);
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
    assert_eq!(refused(date!(2026 - 12 - 22)), "locked");
    assert_eq!(refused(date!(2023 - 03 - 16)), "before_the_rule");
    assert_eq!(refused(date!(2025 - 03 - 13)), "unread");
}

#[test]
fn the_running_day_starts_while_it_is_today_and_after_that_the_lock_is_asked() {
    let ready = Ready::following();
    let start = ready.start_running();
    assert_eq!((start.day.date, start.day.days_left), (RUNNING, 1));
    assert_eq!(
        start.pivots.as_ref().unwrap().session,
        date!(2026 - 12 - 24)
    );
    assert!(!ready.world.candles().join("1MIN/CHAIN").exists());
    let (installed, rows) = (&ready.installed, rows());
    let named = |start: Result<Start, NoStart>| start.unwrap_err().name();
    let shut = date!(2026 - 12 - 24);
    assert_eq!(
        named(installed.start(&rows, shut, RUNNING_EXPIRY)),
        "locked"
    );
    let archived = installed.start(&rows, RUNNING, RUNNING_EXPIRY).unwrap();
    assert_eq!(archived.day.date, RUNNING);
    let running = |date, today| named(installed.start_live(&rows, (date, today), RUNNING_EXPIRY));
    for today in [RUNNING, RUNNING_EXPIRY] {
        let is_free = Lock::on(Index::Nifty, RUNNING).is_none();
        let may_start = installed.may_start(RUNNING, Some(today));
        assert_eq!(may_start, today == RUNNING || is_free);
    }
    for locked in [date!(2026 - 12 - 24), date!(2024 - 06 - 04)] {
        assert_eq!(running(locked, locked), "locked");
    }
}

#[test]
fn a_part_that_is_not_there_is_named_and_nothing_is_installed() {
    let ready = Ready::shared();
    let empty = tempfile::tempdir().unwrap();
    let at = |whatif: PathBuf| {
        let candles = ready.world.candles();
        Installed::read(&Folders { whatif, candles }, &rows()).unwrap_err()
    };
    assert!(at(empty.path().to_path_buf()).contains("rule.json"));
    std::fs::copy(ready.world.rule(), empty.path().join("rule.json")).unwrap();
    let why = at(empty.path().to_path_buf());
    assert!(why.contains("NIFTY.parquet"), "{why}");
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
    copied("minutes/NIFTY.parquet");
    let read = || {
        let folders = Folders {
            whatif: folder.path().to_path_buf(),
            candles: ready.world.candles(),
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
        candles: ready.world.candles(),
    };
    assert!(WhatIf::reading(nowhere, rows()).desk().await.is_none());
}
