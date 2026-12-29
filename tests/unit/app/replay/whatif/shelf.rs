use super::*;
use crate::replay::whatif::engine::{Base, Picture};
use crate::replay::whatif::installed::tests::Ready;
use crate::replay::whatif::kept::CHARTS_KEPT;
use crate::replay::whatif::side::Played;
use crate::replay::whatif::whatif_days::ends;
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::whatif::cloud::edges;
use ssp_core::whatif::paths::Paths;
use ssp_core::whatif::priced::NotPriced;
use ssp_core::whatif::start::Start;
use ssp_core::whatif::turns::NotCounted;

pub(crate) struct Minutes {
    ready: Arc<Ready>,
    start: Arc<Start>,
    day: Arc<CandleReplayDay>,
}

impl Minutes {
    pub(crate) fn new() -> Self {
        let ready = Ready::shared();
        let start = ready.start();
        let nifty = Underlying::from_name("NIFTY").unwrap();
        let ltp = [Column::Price(PriceField::Ltp)];
        let candles = ready.world.candles();
        let day = CandleReplayDay::open_index(&candles, nifty, start.day.date, &ltp);
        Self {
            day: Arc::new(day.unwrap()),
            ready,
            start,
        }
    }

    pub(crate) fn known(&self, minute: u64) -> Known {
        self.start.known(self.day.as_ref(), ends(minute)).unwrap()
    }

    pub(crate) fn played(&self) -> Played {
        Played::Minutes(Arc::clone(&self.day))
    }

    pub(crate) fn asked(&self, seed: u64) -> Asked {
        Asked {
            start: Arc::clone(&self.start),
            seed,
            line: None,
        }
    }

    pub(crate) fn set(&self, shelf: &Shelf, minute: u64) -> u64 {
        self.set_with(shelf, minute, 417)
    }

    pub(crate) fn set_with(&self, shelf: &Shelf, minute: u64, seed: u64) -> u64 {
        assert!(self.ready.world.rule().is_file());
        shelf.set(self.asked(seed), self.known(minute), ends(minute))
    }
}

fn picture(known: Arc<Known>, level: f32) -> Picture {
    let spot: Vec<f32> = (0..2 * 62).map(|at| level + at as f32).collect();
    let paths = Paths::of(1, 2, [spot.clone(), spot.clone(), spot]);
    let base = Base {
        edges: edges(&paths.spots()),
        lines: [0, 1, 1],
        alike: None,
        turns: Err(NotCounted::TooLate),
        explained: Vec::new(),
        expected: Err(NotPriced::NotReachedYet),
        charts: Mutex::default(),
        known,
        paths,
    };
    Picture {
        base: Arc::new(base),
        added: None,
    }
}

fn no_chart(asked: &[Of]) -> Vec<(Of, Charted)> {
    asked.iter().map(|of| (*of, Err("no_smile"))).collect()
}

pub(super) fn made(known: Arc<Known>) -> Drawn {
    let level = known.second() as f32;
    Ok((picture(known, level), no_chart(&IN_VIEW_AT_FIRST)))
}

pub(super) fn line_refused(known: Arc<Known>) -> Drawn {
    let drawn = Picture {
        added: Some(Err("line_out_of_reach")),
        ..picture(known, 1.0)
    };
    Ok((drawn, Vec::new()))
}

pub(super) fn serve(shelf: &Shelf) -> u64 {
    let Job { setting, work } = shelf.work(false).unwrap();
    let Work::Draw(known, in_view) = work else {
        panic!("a picture was due");
    };
    let second = known.second();
    let level = second as f32;
    let drawn = Ok((picture(known, level), no_chart(&in_view)));
    shelf.drawn((&setting, second), drawn);
    second
}

pub(super) fn state(shelf: &Shelf) -> Value {
    shelf.state(false, Value::Null)
}

#[test]
fn a_newer_minute_takes_the_older_one_s_place_and_the_older_counts_as_left_out() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    assert_eq!(state(&shelf), Value::Null);
    held.set(&shelf, 100);
    assert_eq!(state(&shelf)["minute_ts"], Value::Null);
    assert_eq!(serve(&shelf), ends(100));
    shelf.reach(ends(103));
    for minute in [101, 102, 103] {
        shelf.hand(held.known(minute));
    }
    assert_eq!(shelf.state(true, Value::Null)["waiting"], true);
    assert_eq!(serve(&shelf), ends(103));
    let now = state(&shelf);
    assert_eq!(
        (&now["version"], &now["left_out"], &now["waiting"]),
        (&json!(2), &json!(2), &json!(false))
    );
    assert_eq!(now["minute_ts"], json!(ends(103) * 1_000));
    assert!(shelf.work(false).is_none());
}

#[test]
fn a_picture_of_a_minute_the_replay_went_back_behind_is_thrown_away() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    held.set(&shelf, 100);
    serve(&shelf);
    shelf.reach(ends(110));
    shelf.hand(held.known(110));
    let Job { setting, work } = shelf.work(false).unwrap();
    let Work::Draw(known, _) = work else { panic!() };
    shelf.rewind(ends(105));
    let late = picture(known, 1.0);
    shelf.drawn((&setting, ends(110)), Ok((late, Vec::new())));
    assert_eq!(state(&shelf)["minute_ts"], json!(ends(100) * 1_000));
    shelf.rewind(ends(99));
    let now = state(&shelf);
    assert_eq!(
        (&now["minute_ts"], &now["version"]),
        (&Value::Null, &json!(1))
    );
    assert!(matches!(shelf.view(&[Of::Spot]), Answer::NotYet));
}

#[test]
fn a_picture_of_a_setting_that_was_changed_is_thrown_away_and_versions_only_rise() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    let first = held.set(&shelf, 100);
    let old = shelf.setting().unwrap();
    serve(&shelf);
    let second = held.set(&shelf, 100);
    assert!(second > first);
    assert!(matches!(shelf.first_of(first), Answer::Gone));
    let late = picture(Arc::new(held.known(100)), 1.0);
    shelf.drawn((&old, ends(100)), Ok((late, Vec::new())));
    assert!(matches!(shelf.first_of(second), Answer::NotYet));
    serve(&shelf);
    assert_eq!(state(&shelf)["version"], 2);
    shelf.clear();
    assert_eq!(state(&shelf), Value::Null);
    assert!(shelf.work(false).is_none() && shelf.work(true).is_none());
    assert!(matches!(shelf.view(&[Of::Spot]), Answer::Gone));
}

#[test]
fn a_chart_that_is_not_in_view_is_drawn_when_asked_and_belongs_to_the_picture_shown() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    held.set(&shelf, 100);
    serve(&shelf);
    let asked = [Of::Spot, Of::Put(2_500_000)];
    assert!(matches!(shelf.view(&asked), Answer::NotYet));
    let Some(Work::Chart(shown, lacking)) = shelf.work(false).map(|job| job.work) else {
        panic!("a chart was due");
    };
    assert_eq!(lacking, [Of::Put(2_500_000)]);
    shelf.charted(shown.version, no_chart(&lacking));
    let Answer::Ready(view) = shelf.view(&asked) else {
        panic!("both are drawn");
    };
    let order: Vec<Of> = view.charts.iter().map(|(of, _)| *of).collect();
    assert_eq!(order, asked);
    shelf.reach(ends(101));
    shelf.hand(held.known(101));
    serve(&shelf);
    assert!(
        matches!(shelf.view(&asked), Answer::Ready(_)),
        "both are in view"
    );
    shelf.charted(shown.version, no_chart(&[Of::Call(1)]));
    assert!(matches!(shelf.view(&[Of::Call(1)]), Answer::NotYet));
}

#[test]
fn no_more_charts_are_kept_than_the_limit_and_those_in_view_stay() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    held.set(&shelf, 100);
    serve(&shelf);
    for strike in 1..=CHARTS_KEPT as i64 {
        assert!(matches!(shelf.view(&[Of::Call(strike)]), Answer::NotYet));
        let Work::Chart(shown, lacking) = shelf.work(false).unwrap().work else {
            panic!("a chart was due");
        };
        shelf.charted(shown.version, no_chart(&lacking));
        assert!(matches!(shelf.view(&[Of::Call(strike)]), Answer::Ready(_)));
    }
    assert!(shelf.lock().charts.len() <= CHARTS_KEPT);
}

#[test]
fn a_minute_left_out_is_traced_when_nothing_else_is_due_and_a_new_version_tells_of_it() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    held.set(&shelf, 100);
    serve(&shelf);
    shelf.reach(ends(320));
    for minute in [101, 301, 320] {
        shelf.hand(held.known(minute));
    }
    serve(&shelf);
    let Some(Work::Trace(known)) = shelf.work(true).map(|job| job.work) else {
        panic!("a trace was due");
    };
    assert_eq!(
        known.second(),
        ends(101),
        "an hour after 301 the day is over"
    );
    let setting = shelf.setting().unwrap();
    shelf.traced(&setting, ends(101), Some([1.0, 2.0]));
    assert!(shelf.work(true).is_none());
    assert_eq!(state(&shelf)["version"], 3);
    let Answer::Ready(view) = shelf.view(&[Of::Spot]) else {
        panic!();
    };
    let traced: Vec<u64> = view.ago.keys().copied().collect();
    assert_eq!(traced, [ends(100), ends(101), ends(320)]);
    assert_eq!(view.ago[&ends(101)], [1.0, 2.0]);
    assert_eq!(view.first.unwrap().second, ends(100));
}

#[test]
fn a_minute_that_cannot_be_drawn_is_named_and_the_picture_before_it_stands() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    let number = held.set(&shelf, 100);
    serve(&shelf);
    let refused = Refused {
        reason: "no_smile",
        words: "why".to_string(),
        second: ends(101),
    };
    shelf.reach(ends(101));
    shelf.refuse(refused);
    let now = state(&shelf);
    let named = json!({"reason": "no_smile", "ts": ends(101) * 1_000});
    assert_eq!(now["refused"], named);
    assert_eq!(now["minute_ts"], json!(ends(100) * 1_000));
    assert!(matches!(shelf.first_of(number), Answer::Ready(Ok(_))));
    shelf.reach(ends(102));
    shelf.hand(held.known(102));
    serve(&shelf);
    assert_eq!(state(&shelf)["refused"], Value::Null);
}

#[test]
fn a_line_alone_is_a_new_setting_over_the_paths_that_stand_and_the_ranked_picture_goes_on() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    assert_eq!(shelf.with_line(None), None);
    held.set(&shelf, 100);
    assert_eq!(shelf.with_line(None), None);
    serve(&shelf);
    let first = shelf.shown().unwrap();
    let line = Some(AddedLine::Move { percent: 1.0 });
    let number = shelf.with_line(line.clone()).unwrap();
    assert_eq!(number, first.setting.number + 1);
    assert_eq!(state(&shelf)["minute_ts"], json!(ends(100) * 1_000));
    assert!(matches!(shelf.first_of(number), Answer::NotYet));
    assert_eq!(serve(&shelf), ends(100));
    let Answer::Ready(Ok(shown)) = shelf.first_of(number) else {
        panic!("the picture with the line was due");
    };
    assert_eq!((shown.version, &shown.setting.line), (2, &line));
    assert_eq!(shelf.with_line(line), Some(number));
    assert!(shelf.work(false).is_none());
    let Answer::Ready(view) = shelf.view(&[Of::Spot]) else {
        panic!("the charts in view were drawn with it");
    };
    let ranked = view.kept.unwrap();
    assert_eq!(ranked.version, 1);
    let whole = &first.picture.paths;
    assert_eq!(ranked.paths, whole.to_rank());
    assert_eq!(ranked.paths.spots().path(3), whole.spots().path(3));
}

#[test]
fn a_line_added_while_a_newer_minute_is_drawn_does_not_lose_that_minute() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    held.set(&shelf, 100);
    serve(&shelf);
    shelf.reach(ends(101));
    shelf.hand(held.known(101));
    let Job { setting, work } = shelf.work(false).unwrap();
    let Work::Draw(known, _) = work else { panic!() };
    shelf.with_line(Some(AddedLine::Move { percent: 1.0 }));
    let late = picture(known, 1.0);
    shelf.drawn((&setting, ends(101)), Ok((late, Vec::new())));
    assert_eq!(state(&shelf)["minute_ts"], json!(ends(100) * 1_000));
    assert_eq!(serve(&shelf), ends(101));
}
