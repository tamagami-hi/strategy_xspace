use super::board::Board;
use super::boards::Boards;
use super::*;
use crate::clock::Clock;
use crate::live::desk::Live;
use crate::live::hours::{Hours as Session, Today};
use crate::live::settings::LiveSetup;
use crate::replay::day::ReplayDay;
use crate::replay::manual::BookAsked;
use crate::replay::refusal::Refusal;
use crate::replay::whatif::added::AddedLine;
use crate::replay::whatif::engine::{Of, base};
use crate::replay::whatif::installed::Desk;
use crate::replay::whatif::installed::tests::Ready;
use crate::replay::whatif::live_world::{ends, nifty, recorded};
use crate::replay::whatif::shelf::{Answer, Asked, Shown};
use crate::replay::whatif::whatif_days::{RUNNING as DAY, RUNNING_EXPIRY as EXPIRY};
use crate::replay::whatif::whatif_world::INDEX_MINUTES;
use crate::replay::whatif::{NotSet, RealAsked, WhatIfAsked};
use crate::replay::{Control, ControlError};
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField, QuantityField};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::live::day::RunningDay;
use ssp_core::live::minute::Minute;
use ssp_core::live::rows::Newest;
use ssp_core::whatif::played::Closes;
use ssp_core::whatif::spot::Hours;
use ssp_core::whatif::start::Start;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use time::OffsetDateTime;

const LATE: u64 = 345;
const CLOSES_AT: u64 = INDEX_MINUTES as u64;
const LONG: Duration = Duration::from_secs(180);
const A_WHILE: Duration = Duration::from_millis(400);

struct HeldClock(Mutex<u64>);

impl Clock for HeldClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(*self.0.lock().unwrap() as i64).unwrap()
    }
}

struct Fed {
    ready: Arc<Ready>,
    desk: Desk,
    live: Arc<Live>,
    board: Arc<Board>,
    clock: Arc<HeldClock>,
    replays: Arc<Replays>,
    boards: Arc<Boards>,
}

fn days(ready: &Ready) -> &'static [RunningDay] {
    static DAYS: OnceLock<Vec<RunningDay>> = OnceLock::new();
    DAYS.get_or_init(|| recorded(&ready.world.archive()))
}

impl Fed {
    fn until(minute: u64) -> Self {
        let ready = Ready::following();
        let live = Arc::new(Live::of(&LiveSetup::from_lookup(|_| None), None));
        let at = |minute| OffsetDateTime::from_unix_timestamp(ends(minute) as i64).unwrap();
        live.begin(Today::Session(Session {
            date: DAY,
            open: at(0),
            close: at(385),
        }));
        live.turn_on(nifty()).unwrap();
        let hours = Hours {
            open: ends(0),
            close: ends(CLOSES_AT),
        };
        let board = Board::new(Arc::clone(&live), (nifty(), DAY), hours);
        let fed = Self {
            desk: Desk::sharing(Arc::clone(&ready.installed)),
            board: Arc::new(board),
            clock: Arc::new(HeldClock(Mutex::new(ends(minute)))),
            replays: Arc::default(),
            boards: Arc::default(),
            live,
            ready,
        };
        if minute > 0 {
            fed.feed(minute);
        }
        fed
    }

    fn feed(&self, minute: u64) {
        let day = days(&self.ready)[minute as usize - 1].clone();
        assert_eq!(day.newest(), Some(ends(minute)));
        self.show(day, minute);
    }

    fn show(&self, day: RunningDay, minute: u64) {
        *self.clock.0.lock().unwrap() = ends(minute) + 2;
        self.live.show(nifty(), day);
    }

    fn open(&self) -> Arc<Handle> {
        let clock: Arc<dyn Clock> = self.clock.clone();
        let (on, with) = (
            (Arc::clone(&self.board), None),
            (self.boards.clone(), clock),
        );
        let opened = self.replays.open_live((Uuid::now_v7(), 1), on, with);
        opened.unwrap_or_else(|_| panic!("no room")).0
    }

    async fn put(&self, handle: &Handle, line: Option<AddedLine>) -> Result<u64, NotSet> {
        let asked = Asked {
            start: self.start(),
            seed: self.board.seed(),
            line,
        };
        let drawer = Arc::clone(&self.desk.drawer);
        let set = WhatIfAsked::Set { asked, drawer };
        handle.what_if(set).await.unwrap()
    }

    fn start(&self) -> Arc<Start> {
        static START: OnceLock<Arc<Start>> = OnceLock::new();
        Arc::clone(START.get_or_init(|| self.ready.start_running()))
    }
}

async fn once(handle: &Handle, wanted: impl Fn(&Value) -> bool) -> Value {
    let began = Instant::now();
    loop {
        let state = handle.state().await.unwrap();
        if wanted(&state) {
            return state;
        }
        assert!(began.elapsed() < LONG, "it never came: {state}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn drawn_at(handle: &Handle, minute: u64) -> Shown {
    let wanted = json!(ends(minute) * 1_000);
    once(handle, |state| state["what_if"]["minute_ts"] == wanted).await;
    handle.shelf().shown().unwrap()
}

fn versions(state: &Value) -> [&Value; 2] {
    [&state["what_if"]["version"], &state["ts"]]
}

#[tokio::test]
async fn a_new_picture_comes_with_each_minute_and_never_between_two() {
    let fed = Fed::until(LATE);
    let handle = fed.open();
    let state = once(&handle, |state| state["ts"] == json!(ends(LATE) * 1_000)).await;
    assert_eq!(
        (&state["playing"], &state["speed"]),
        (&json!(true), &json!(1))
    );
    assert_eq!(state["what_if"], Value::Null);
    assert!(state["spot_paise"].is_i64() && state["vix_x100"].is_i64());
    fed.put(&handle, None).await.unwrap();
    let first = drawn_at(&handle, LATE).await;
    fed.put(&handle, None).await.unwrap();
    tokio::time::sleep(A_WHILE).await;
    let state = handle.state().await.unwrap();
    assert_eq!(versions(&state), [&json!(1), &json!(ends(LATE) * 1_000)]);
    for (minute, version) in [(LATE + 1, 2), (LATE + 2, 3)] {
        fed.feed(minute);
        assert_eq!(drawn_at(&handle, minute).await.version, version);
    }
    let Answer::Ready(view) = handle.shelf().view(&[Of::Spot]) else {
        panic!("the charts in view are drawn with each minute");
    };
    let kept = view.kept.unwrap();
    assert_eq!(
        (kept.version, kept.setting.number),
        (1, first.setting.number)
    );
}

#[tokio::test]
async fn minutes_that_come_together_are_one_picture_of_the_newest() {
    let fed = Fed::until(LATE);
    let handle = fed.open();
    fed.put(&handle, None).await.unwrap();
    drawn_at(&handle, LATE).await;
    fed.feed(LATE + 4);
    assert_eq!(drawn_at(&handle, LATE + 4).await.version, 2);
}

#[tokio::test]
async fn the_live_picture_is_the_one_that_a_replay_of_the_same_minute_draws() {
    let fed = Fed::until(LATE);
    let handle = fed.open();
    fed.put(&handle, None).await.unwrap();
    let live = drawn_at(&handle, LATE).await.picture;
    let archive = fed.ready.world.archive();
    let columns = [
        Column::Price(PriceField::Ltp),
        Column::Quantity(QuantityField::Volume),
    ];
    let day = DayColumns::open(&archive, nifty(), DAY, &columns);
    let known = fed.start().known(&day.unwrap(), ends(LATE)).unwrap();
    let start = fed.start();
    let on = (start.as_ref(), fed.board.seed());
    let past = base(&fed.ready.installed, on, Arc::new(known));
    let past = past.unwrap();
    assert_eq!(live.paths, past.paths);
    assert_eq!((&live.edges, live.lines), (&past.edges, past.lines));
}

#[tokio::test]
async fn all_who_look_share_one_drawing_and_a_line_is_the_session_s_own() {
    let fed = Fed::until(LATE);
    let (one, two) = (fed.open(), fed.open());
    fed.put(&one, None).await.unwrap();
    fed.put(&two, None).await.unwrap();
    let base = async |handle| Arc::clone(&drawn_at(handle, LATE).await.picture.base);
    let first = base(&one).await;
    assert!(Arc::ptr_eq(&first, &base(&two).await));
    let line = Some(AddedLine::Move { percent: 0.5 });
    fed.put(&one, line.clone()).await.unwrap();
    once(&one, |state| state["what_if"]["version"] == 2).await;
    let shown = one.shelf().shown().unwrap();
    assert!(Arc::ptr_eq(&first, &shown.picture.base));
    assert!(shown.picture.added.as_ref().unwrap().is_ok());
    assert_eq!(two.shelf().shown().unwrap().version, 1);
    assert!(two.shelf().shown().unwrap().picture.added.is_none());
    fed.feed(LATE + 1);
    let [one, two] = [
        drawn_at(&one, LATE + 1).await,
        drawn_at(&two, LATE + 1).await,
    ];
    assert_eq!((one.version, two.version), (3, 2));
    assert_eq!((&one.setting.line, &two.setting.line), (&line, &None));
    assert!(Arc::ptr_eq(&one.picture.base, &two.picture.base));
}

#[tokio::test]
async fn the_last_minutes_are_not_drawn_and_at_the_close_the_last_picture_stands() {
    let fed = Fed::until(CLOSES_AT - 2);
    let handle = fed.open();
    fed.put(&handle, None).await.unwrap();
    drawn_at(&handle, CLOSES_AT - 2).await;
    fed.feed(CLOSES_AT - 1);
    let ts = json!(ends(CLOSES_AT - 1) * 1_000);
    let state = once(&handle, |state| state["ts"] == ts).await;
    assert_eq!(state["playing"], true);
    let late = fed.open();
    assert_eq!(fed.put(&late, None).await, Err(NotSet::TooLate));
    fed.feed(CLOSES_AT + 3);
    let state = once(&handle, |state| state["playing"] == false).await;
    assert_eq!(state["ts"], json!(ends(CLOSES_AT) * 1_000));
    assert_eq!(
        state["what_if"]["minute_ts"],
        json!(ends(CLOSES_AT - 2) * 1_000)
    );
    assert_eq!(state["what_if"]["version"], 1);
    assert_eq!(state["what_if"]["refused"], Value::Null);
    let candles = fed.board.candles().unwrap();
    assert_eq!(candles.seconds().last(), Some(&ends(CLOSES_AT)));
}

#[tokio::test]
async fn before_the_first_whole_minute_nothing_is_drawn_and_the_day_has_no_candles() {
    let fed = Fed::until(0);
    let handle = fed.open();
    let state = handle.state().await.unwrap();
    assert_eq!(
        (&state["ts"], &state["spot_paise"]),
        (&json!(ends(0) * 1_000), &Value::Null)
    );
    let too_early = Err(NotSet::TooEarly(ends(5)));
    assert_eq!(fed.put(&handle, None).await, too_early);
    assert!(handle.day.upgrade().is_none());
    let fed = Fed::until(4);
    assert_eq!(fed.put(&fed.open(), None).await, too_early);
}

#[tokio::test]
async fn a_minute_with_too_many_missing_before_it_is_refused_and_the_next_whole_one_goes_on() {
    let fed = Fed::until(LATE);
    let handle = fed.open();
    fed.put(&handle, None).await.unwrap();
    drawn_at(&handle, LATE).await;
    let whole = &days(&fed.ready)[LATE as usize + 1];
    let mut holed = RunningDay::begun(*whole.of());
    let kept = whole.minutes().filter(|minute| minute.ends > ends(200));
    let kept: Vec<u64> = kept.map(|minute| minute.ends).collect();
    let fresh = recorded(&fed.ready.world.archive()).pop().unwrap();
    for minute in fresh.minutes().filter(|minute| kept.contains(&minute.ends)) {
        holed.add(again(minute));
    }
    fed.show(holed, LATE + 2);
    let state = once(&handle, |state| !state["what_if"]["refused"].is_null()).await;
    let refused = json!({"reason": "minutes_missing", "ts": ends(LATE + 2) * 1_000});
    assert_eq!(state["what_if"]["refused"], refused);
    assert_eq!(state["what_if"]["minute_ts"], json!(ends(LATE) * 1_000));
    fed.feed(LATE + 3);
    drawn_at(&handle, LATE + 3).await;
    assert_eq!(
        handle.state().await.unwrap()["what_if"]["refused"],
        Value::Null
    );
}

fn again(minute: &Minute) -> Minute {
    Minute {
        ends: minute.ends,
        source: minute.source,
        opened: minute.opened,
        index: minute.index,
        vix: minute.vix,
        strikes: Arc::clone(&minute.strikes),
        calls: minute.calls.clone(),
        puts: minute.puts.clone(),
        rows: Arc::clone(&minute.rows),
    }
}

#[tokio::test]
async fn it_has_no_clock_takes_no_order_and_reads_the_real_day_as_far_as_it_has_gone() {
    let fed = Fed::until(LATE);
    let handle = fed.open();
    fed.put(&handle, None).await.unwrap();
    let shown = drawn_at(&handle, LATE).await;
    for control in [Control::Pause, Control::Seek(ends(10)), Control::Speed(5)] {
        let refused = handle.control(control).await;
        assert_eq!(refused, Err(ControlError::LiveHasNoClock));
    }
    let book = handle.book(BookAsked::Read).await.unwrap();
    assert_eq!(book, Err(Refusal::WhatIfAttached));
    fed.feed(LATE + 1);
    drawn_at(&handle, LATE + 1).await;
    let real = async |minute| {
        let asked = RealAsked {
            desk: Arc::new(Desk::sharing(Arc::clone(&fed.ready.installed))),
            shown: shown.clone(),
            legs: Vec::new(),
            second: ends(minute),
        };
        handle.real(asked).await.unwrap().unwrap().there
    };
    let there = real(LATE + 1).await.unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(there.known.second(), ends(LATE + 1));
    assert_eq!(real(LATE + 2).await.err(), Some("not_reached_yet"));
    let Some(ReplayDay::Candles(day)) = handle.day.upgrade() else {
        panic!("the day so far is there for the charts");
    };
    assert_eq!(day.seconds().last(), Some(&ends(LATE + 1)));
    assert_eq!(day.expiry(), Some(EXPIRY));
}

#[tokio::test]
async fn it_is_found_again_by_its_owner_and_ends_when_nobody_has_looked_for_half_an_hour() {
    let fed = Fed::until(LATE);
    let handle = fed.open();
    handle.state().await.unwrap();
    let found = |owner, date| fed.replays.live_of(owner, (nifty(), date));
    assert_eq!(found(handle.owner, DAY).unwrap().id, handle.id);
    assert!(found(Uuid::now_v7(), DAY).is_none());
    assert!(found(handle.owner, EXPIRY).is_none());
    let listener = handle.listen();
    *fed.clock.0.lock().unwrap() = ends(LATE) + 31 * 60;
    tokio::time::sleep(A_WHILE).await;
    assert!(found(handle.owner, DAY).is_some(), "somebody listens");
    drop(listener);
    let began = Instant::now();
    while found(handle.owner, DAY).is_some() {
        assert!(began.elapsed() < LONG, "it still runs");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[test]
fn the_seed_is_of_the_index_and_the_day() {
    let fed = Fed::until(0);
    let of = |name: &str, date| {
        let hours = fed.board.hours;
        let underlying = Underlying::from_name(name).unwrap();
        Board::new(Arc::clone(&fed.live), (underlying, date), hours).seed()
    };
    let seeds = [of("NIFTY", DAY), of("SENSEX", DAY), of("NIFTY", EXPIRY)];
    assert_eq!(seeds[0], fed.board.seed());
    assert!(seeds[0] != seeds[1] && seeds[0] != seeds[2] && seeds[1] != seeds[2]);
    assert!(seeds.iter().all(|seed| *seed <= u64::from(u32::MAX)));
    assert!(Boards::default().of(nifty()).is_none());
}

#[tokio::test]
async fn between_two_minutes_the_newest_second_moves_and_the_picture_stands() {
    let fed = Fed::until(LATE);
    let handle = fed.open();
    fed.put(&handle, None).await.unwrap();
    drawn_at(&handle, LATE).await;
    let at = |second: u64, index: f64| Newest {
        second: ends(LATE) + second,
        closes: Closes {
            index: Some(index),
            vix: Some(14.25),
        },
    };
    let mut below = Vec::new();
    for (second, index) in [(20, 24_000.0), (40, 26_000.0)] {
        fed.live.reach(nifty(), Some(at(second, index)));
        let ts = json!((ends(LATE) + second) * 1_000);
        let state = once(&handle, |state| state["ts"] == ts).await;
        assert_eq!(state["spot_paise"], json!((index * 100.0) as i64));
        assert_eq!(state["vix_x100"], json!(1_425));
        assert_eq!(state["what_if"]["version"], 1);
        assert_eq!(state["what_if"]["near"]["ts"], ts);
        below.push(state["what_if"]["near"]["below"].as_u64().unwrap());
    }
    assert_eq!(below, [0, 2_000]);
    let of_another_day = Newest {
        second: ends(0) + 86_400,
        ..at(0, 1.0)
    };
    fed.live.reach(nifty(), Some(of_another_day));
    tokio::time::sleep(A_WHILE).await;
    let state = handle.state().await.unwrap();
    assert_eq!(state["ts"], json!((ends(LATE) + 40) * 1_000));
}
