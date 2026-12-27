use super::*;
use crate::clock::SystemClock;
use crate::replay::alert_market::OptionPricing;
use crate::replay::book::{Contract, Instrument};
use crate::replay::day::{Priced, ReplayDay, Watched};
use crate::replay::futures::{Futures, NoFutures};
use crate::replay::manual::{Asked as Order, BookAsked, ManualRows};
use crate::replay::refusal::Refusal;
use crate::replay::whatif::engine::{Of, contract_of};
use crate::replay::whatif::installed::Desk;
use crate::replay::whatif::installed::tests::{Ready, rows};
use crate::replay::whatif::shelf::Answer;
use crate::replay::whatif::whatif_days::ends;
use crate::replay::whatif::whatif_files::write_chain;
use crate::replay::whatif::whatif_world::{DAY, EXPIRY, OPENS_AT, levels};
use crate::replay::{Control, NewSession, Replays};
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField, QuantityField, Side as ChainSide};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::exchange::{Exchange, UnderlyingKind};
use ssp_core::results::fills::Side;
use ssp_core::tables::{InstrumentKind, LotSizeRow};
use std::path::Path;
use std::time::{Duration, Instant};
use uuid::Uuid;

const LONG: Duration = Duration::from_secs(180);
const LATE: u64 = 345;
const LAST: u64 = 359;
const PRICES: [Column; 2] = [
    Column::Price(PriceField::Ltp),
    Column::Quantity(QuantityField::Volume),
];

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

fn by_the_minute(candles: &Path) -> ReplayDay {
    let day = CandleReplayDay::open_index(candles, nifty(), DAY, &PRICES[..1]).unwrap();
    ReplayDay::Candles(Arc::new(day))
}

fn by_the_second(archive: &Path) -> ReplayDay {
    let day = DayColumns::open(archive, nifty(), DAY, &PRICES).unwrap();
    ReplayDay::Chain(Arc::new(day))
}

fn by_hand(day: &ReplayDay) -> ManualRows {
    let rows = rows();
    ManualRows {
        underlying: "NIFTY".to_string(),
        kind: UnderlyingKind::Index,
        date: DAY,
        exchange: Some(Exchange::Nse),
        sessions: rows.sessions,
        holidays: rows.holidays,
        lot_sizes: vec![LotSizeRow {
            id: 1,
            underlying: "NIFTY".to_string(),
            instrument_kind: InstrumentKind::IndexOption,
            lot_size: 65,
            first_expiry: DAY,
            verified: false,
        }],
        rates: rows.rates,
        charges: Vec::new(),
        futures: Futures::Missing(NoFutures::NoFile {
            folder: "INDICES_FnO",
            date: DAY,
        }),
        pricing: OptionPricing::of(day),
        priced: Priced::of_day(day),
        stand_ins: Vec::new(),
        no_lot: Vec::new(),
    }
}

struct Opened {
    ready: Arc<Ready>,
    desk: Desk,
    replays: Arc<Replays>,
    handle: Arc<Handle>,
}

impl Opened {
    async fn at(ready: &Arc<Ready>, day: ReplayDay, minute: u64) -> Self {
        let manual = Some(by_hand(&day));
        Self::with(ready, (day, manual), minute).await
    }

    async fn with(
        ready: &Arc<Ready>,
        (day, manual): (ReplayDay, Option<ManualRows>),
        minute: u64,
    ) -> Self {
        let replays = Arc::new(Replays::default());
        let opened = replays.open(NewSession {
            owner: Uuid::now_v7(),
            most: 1,
            watched: Watched::Index(nifty()),
            day,
            clock: Arc::new(SystemClock),
            attached: None,
            manual,
        });
        let handle = opened.unwrap_or_else(|_| panic!("no room")).handle;
        handle.control(Control::Seek(ends(minute))).await.unwrap();
        Self {
            ready: Arc::clone(ready),
            desk: Desk::sharing(Arc::clone(&ready.installed)),
            replays,
            handle,
        }
    }

    async fn asked(&self, seed: u64) -> Result<u64, NotSet> {
        let set = WhatIfAsked::Set {
            asked: Asked {
                start: self.ready.start(),
                seed,
                line: None,
            },
            drawer: Arc::clone(&self.desk.drawer),
        };
        self.handle.what_if(set).await.unwrap()
    }

    async fn state(&self) -> Value {
        self.handle.state().await.unwrap()["what_if"].clone()
    }

    async fn once(&self, wanted: impl Fn(&Value) -> bool) -> Value {
        let began = Instant::now();
        loop {
            let state = self.state().await;
            if wanted(&state) {
                return state;
            }
            assert!(began.elapsed() < LONG, "it never came: {state}");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    async fn drawn_at(&self, minute: u64) -> Value {
        let wanted = json!(ends(minute) * 1_000);
        self.once(|state| state["minute_ts"] == wanted).await
    }

    async fn control(&self, control: Control) {
        self.handle.control(control).await.unwrap();
    }

    fn picture(&self) -> String {
        let shown = self.handle.shelf().shown().unwrap();
        let Answer::Ready(view) = self.handle.shelf().view(&[Of::AtmStraddle]) else {
            panic!("the straddle is in view");
        };
        let straddle = view.charts[0].1.as_ref().unwrap();
        let picture = &shown.picture;
        let (edges, lines) = (&picture.edges, picture.lines);
        format!("{:?} {edges:?} {lines:?} {straddle:?}", picture.paths)
    }
}

#[tokio::test]
async fn each_step_of_a_candle_day_draws_its_minute_and_going_back_draws_the_same_again() {
    let ready = Ready::shared();
    let day = by_the_minute(&ready.world.candles());
    let opened = Opened::at(&ready, day, LATE).await;
    assert_eq!(opened.state().await, Value::Null);
    opened.asked(417).await.unwrap();
    let first = opened.drawn_at(LATE).await;
    assert_eq!(
        (&first["version"], &first["near"]),
        (&json!(1), &Value::Null)
    );
    let mut drawn = vec![opened.picture()];
    for minute in LATE + 1..LATE + 4 {
        opened.control(Control::Step(60)).await;
        opened.drawn_at(minute).await;
        drawn.push(opened.picture());
    }
    assert!(drawn.windows(2).all(|two| two[0] != two[1]));
    opened.control(Control::Seek(ends(LATE + 1))).await;
    assert_eq!(opened.drawn_at(LATE + 1).await["version"], 5);
    assert!(
        opened.picture() == drawn[1],
        "the same dice, the same picture"
    );
    opened.asked(418).await.unwrap();
    opened.once(|state| state["version"] == 6).await;
    assert!(opened.picture() != drawn[1], "another seed");
}

#[tokio::test]
async fn nothing_of_the_day_after_the_minute_changes_its_picture() {
    let ready = Ready::shared();
    let altered = tempfile::tempdir().unwrap();
    let mut other = levels(DAY);
    for level in &mut other[LATE as usize + 1..] {
        *level += 40_000;
    }
    write_chain(altered.path(), &other);
    let mut drawn = Vec::new();
    for candles in [ready.world.candles(), altered.path().to_path_buf()] {
        let opened = Opened::at(&ready, by_the_minute(&candles), LATE).await;
        opened.asked(417).await.unwrap();
        opened.drawn_at(LATE).await;
        let first = opened.picture();
        opened.control(Control::Step(60)).await;
        opened.drawn_at(LATE + 1).await;
        drawn.push([first, opened.picture()]);
    }
    assert!(drawn[0][0] == drawn[1][0], "the minute itself");
    assert!(drawn[0][1] != drawn[1][1], "the days part a minute later");
}

#[tokio::test]
async fn a_day_by_the_second_is_drawn_once_a_minute_while_near_follows_every_second() {
    let ready = Ready::shared();
    let day = by_the_second(&ready.world.archive());
    let opened = Opened::at(&ready, day, LATE).await;
    opened.asked(417).await.unwrap();
    let first = opened.drawn_at(LATE).await;
    let near = json!({"ts": ends(LATE) * 1_000, "below": 0, "path": 0});
    assert_eq!(first["near"], near, "every path begins at the real price");
    let drawn = opened.picture();
    let mut below = Vec::new();
    for second in [10, 30, 59] {
        let second = ends(LATE) + second;
        opened.control(Control::Seek(second)).await;
        let state = opened.state().await;
        assert_eq!(state["version"], 1, "{second}");
        assert_eq!(state["near"]["ts"], json!(second * 1_000));
        below.push(state["near"]["below"].as_u64().unwrap());
    }
    assert!(below[1] > below[0], "the index stood higher: {below:?}");
    assert!(opened.picture() == drawn);
    opened.control(Control::Seek(ends(LATE + 1))).await;
    assert_eq!(opened.drawn_at(LATE + 1).await["version"], 2);
}

#[tokio::test]
async fn played_at_sixty_times_the_minutes_only_rise_and_each_is_drawn_or_counted() {
    let ready = Ready::shared();
    let day = by_the_second(&ready.world.archive());
    let opened = Opened::at(&ready, day, LATE).await;
    opened.asked(417).await.unwrap();
    opened.drawn_at(LATE).await;
    opened.control(Control::Speed(60)).await;
    opened.control(Control::Play).await;
    let minutes = std::cell::RefCell::new(Vec::new());
    let last = ends(LAST) * 1_000;
    let state = opened
        .once(|state| {
            let minute = state["minute_ts"].as_u64().unwrap();
            minutes.borrow_mut().push(minute);
            minute == last
        })
        .await;
    assert!(minutes.borrow().is_sorted());
    let counted = ["version", "left_out"].map(|of| state[of].as_u64().unwrap());
    assert_eq!(counted[0] + counted[1], LAST - LATE + 1, "{state}");
}

#[tokio::test]
async fn orders_a_strategy_and_a_minute_outside_the_day_refuse_a_what_if() {
    let ready = Ready::shared();
    let candles = ready.world.candles();
    let opened = Opened::at(&ready, by_the_minute(&candles), LATE).await;
    let contract = Contract::Option {
        side: ChainSide::Call,
        strike_paise: OPENS_AT,
    };
    let order = || {
        BookAsked::Place(Order {
            instrument: Instrument {
                expiry: EXPIRY,
                contract,
            },
            side: Side::Buy,
            lots: 1,
            second: None,
            key: None,
        })
    };
    opened.asked(417).await.unwrap();
    let refused = opened.handle.book(order()).await.unwrap();
    assert_eq!(refused, Err(Refusal::WhatIfAttached));
    let dropped = opened.handle.what_if(WhatIfAsked::Drop).await.unwrap();
    assert_eq!((dropped, opened.state().await), (Ok(0), Value::Null));
    opened.handle.book(order()).await.unwrap().unwrap();
    assert_eq!(opened.asked(417).await, Err(NotSet::HasOrders));
    let followed = Opened::with(&ready, (by_the_minute(&candles), None), LATE).await;
    assert_eq!(followed.asked(417).await, Err(NotSet::FollowsAStrategy));
    let seconds = by_the_second(&ready.world.archive());
    let early = Opened::at(&ready, seconds, 0).await;
    let too_early = Err(NotSet::TooEarly(ends(5)));
    assert_eq!(early.asked(417).await, too_early);
    early.control(Control::Seek(ends(5) - 1)).await;
    assert_eq!(early.asked(417).await, too_early);
    early.control(Control::Seek(ends(5))).await;
    early.asked(417).await.unwrap();
    let hours = ready.start().hours();
    assert_eq!(
        NotSet::without_a_minute(hours, ends(5) - 1),
        NotSet::TooEarly(ends(5))
    );
    assert_eq!(NotSet::without_a_minute(hours, ends(5)).name(), "no_minute");
    early.control(Control::Seek(ends(LAST) + 59)).await;
    early.asked(417).await.unwrap();
    early.control(Control::Seek(ends(LAST + 1))).await;
    assert_eq!(early.asked(417).await, Err(NotSet::TooLate));
}

#[tokio::test]
async fn a_replay_that_is_closed_takes_its_pictures_with_it() {
    let ready = Ready::shared();
    let day = by_the_minute(&ready.world.candles());
    let opened = Opened::at(&ready, day, LATE).await;
    let number = opened.asked(417).await.unwrap();
    opened.drawn_at(LATE).await;
    let shelf = Arc::clone(opened.handle.shelf());
    opened.replays.close(opened.handle.id);
    drop(opened);
    let began = Instant::now();
    while Arc::strong_count(&shelf) > 1 {
        assert!(began.elapsed() < LONG, "the session still holds it");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(matches!(shelf.first_of(number), Answer::Gone));
    assert!(shelf.shown().is_none());
}

#[tokio::test]
async fn the_real_day_is_read_up_to_the_replay_s_second_and_never_from_the_minutes_after() {
    let ready = Ready::shared();
    let altered = tempfile::tempdir().unwrap();
    let mut other = levels(DAY);
    for level in &mut other[LATE as usize + 3..] {
        *level += 40_000;
    }
    write_chain(altered.path(), &other);
    let mut told = Vec::new();
    for candles in [ready.world.candles(), altered.path().to_path_buf()] {
        let opened = Opened::at(&ready, by_the_minute(&candles), LATE).await;
        opened.asked(417).await.unwrap();
        opened.drawn_at(LATE).await;
        let shown = opened.handle.shelf().shown().unwrap();
        opened.control(Control::Step(120)).await;
        let read = async |minute: u64| {
            let asked = RealAsked {
                desk: Arc::new(Desk::sharing(Arc::clone(&ready.installed))),
                shown: shown.clone(),
                legs: vec![contract_of(ChainSide::Put, OPENS_AT)],
                second: ends(minute),
            };
            opened.handle.real(asked).await.unwrap().unwrap()
        };
        let there = read(LATE + 2)
            .await
            .there
            .unwrap_or_else(|why| panic!("{why}"));
        assert_eq!((there.known.second(), there.why.len()), (ends(LATE + 2), 3));
        let real = there
            .known
            .prices()
            .price(ChainSide::Put, OPENS_AT as f64 / 100.0);
        told.push(format!("{:?} {real:?}", there.why));
        assert_eq!(read(LATE + 3).await.there.err(), Some("not_reached_yet"));
        opened.control(Control::Seek(ends(LATE - 1))).await;
        let asked = RealAsked {
            desk: Arc::new(Desk::sharing(Arc::clone(&ready.installed))),
            shown: shown.clone(),
            legs: Vec::new(),
            second: ends(LATE),
        };
        let gone = opened.handle.real(asked).await.unwrap();
        assert!(gone.is_none(), "the picture stands after the replay");
    }
    assert_eq!(told[0], told[1]);
}
