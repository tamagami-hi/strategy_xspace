use super::tests::*;
use super::*;
use crate::replay::book::{ExitReason, Instrument};
use crate::replay::refusal::Refusal;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side as ChainSide;

const ENTERED: i64 = 2_500_000;
const RISEN: i64 = 2_520_000;
const PREMIUM: i64 = 10_000;
const BACK: i64 = 11_000;

type Second = (i64, Option<i64>);

fn seconds(of: &[Second]) -> Tape {
    let premiums: Vec<i64> = of.iter().map(|(_, ltp)| ltp.unwrap_or(1)).collect();
    let mut tape = tape(&premiums);
    for (frame, (spot, ltp)) in tape.frames.values_mut().zip(of) {
        (frame.spot, frame.unpriced) = (Some(*spot), ltp.is_none());
    }
    tape
}

fn gone_while(spot: i64) -> Tape {
    let (priced, back) = ((ENTERED, Some(PREMIUM)), (ENTERED, Some(BACK)));
    seconds(&[
        priced,
        priced,
        (spot, None),
        (ENTERED, None),
        (ENTERED, None),
        back,
        back,
        back,
    ])
}

fn underlying(paise: i64) -> Value {
    json!({ "type": "underlying", "value_paise": paise })
}

fn stopped() -> RuleSet {
    rules(risk(underlying(20_000), json!(null)), json!(null))
}

fn events(run: &Run, tape: &Tape, second: u64) -> Vec<Value> {
    let state = run.rules.state_view(run.book.leg(1).unwrap(), second, tape);
    state["events"].as_array().unwrap().clone()
}

fn waits(second: u64, reason: &str, spot: i64) -> Value {
    json!({
        "ts": second * 1_000,
        "kind": "exit_awaits_price",
        "leg": 1,
        "reason": reason,
        "spot_paise": spot,
    })
}

fn exited(second: u64, reason: &str) -> Value {
    json!({
        "ts": second * 1_000,
        "kind": "exit",
        "leg": 1,
        "reason": reason,
        "price_paise": BACK,
    })
}

#[test]
fn a_level_on_the_underlying_reached_without_the_leg_s_price_closes_it_at_its_next_one() {
    let targeted = rules(risk(json!(null), underlying(20_000)), json!(null));
    for (set, spot, reason, said) in [
        (stopped(), RISEN, ExitReason::Stop, "stop"),
        (targeted, ENTERED - 20_000, ExitReason::Target, "target"),
    ] {
        let tape = gone_while(spot);
        let run = sold(&tape, ChainSide::Call, set).to(&tape, OPEN + 7);
        assert_eq!(run.exits(), [(1, OPEN + 5, BACK, reason)]);
        let every = [waits(OPEN + 2, said, spot), exited(OPEN + 5, said)];
        assert_eq!(events(&run, &tape, OPEN + 4), every[..1]);
        assert_eq!(events(&run, &tape, OPEN + 7), every);
    }
}

fn trailed() -> RuleSet {
    let trailing = json!({
        "stop_loss": underlying(20_000), "target": null, "check_on": { "type": "ltp" },
        "trailing": { "x": underlying(10_000), "y": underlying(10_000) }
    });
    rules(trailing, json!(null))
}

#[test]
fn a_trail_on_the_underlying_follows_it_and_is_reached_without_the_leg_s_price() {
    let fallen = ENTERED - 30_000;
    let priced = (ENTERED, Some(PREMIUM));
    let after = (ENTERED - 5_000, Some(BACK));
    let followed = seconds(&[priced, (fallen, None), after, after, after]);
    let run = sold(&followed, ChainSide::Call, trailed()).to(&followed, OPEN + 4);
    assert_eq!(run.exits(), [(1, OPEN + 3, BACK, ExitReason::Trail)]);
    assert_eq!(
        events(&run, &followed, OPEN + 4),
        [exited(OPEN + 3, "trail")]
    );
    let state = run
        .rules
        .state_view(run.book.leg(1).unwrap(), OPEN + 1, &followed);
    assert_eq!(state["stop_underlying_paise"], json!(2_490_000.0));
    let reached = (ENTERED - 5_000, None);
    let gone = seconds(&[priced, (fallen, None), reached, reached, after]);
    let run = sold(&gone, ChainSide::Call, trailed()).to(&gone, OPEN + 4);
    assert_eq!(run.exits(), [(1, OPEN + 4, BACK, ExitReason::Trail)]);
    assert_eq!(
        events(&run, &gone, OPEN + 4)[0],
        waits(OPEN + 2, "trail", ENTERED - 5_000)
    );
}

#[test]
fn a_seek_while_the_exit_waits_shows_the_book_as_playing_there_does() {
    let tape = gone_while(RISEN);
    let set = rules(
        risk(underlying(20_000), json!(null)),
        json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 }),
    );
    let far = sold(&tape, ChainSide::Call, set.clone()).to(&tape, OPEN + 7);
    assert_eq!(far.book.leg(2).unwrap().entry_second, OPEN + 6);
    for second in OPEN..=OPEN + 7 {
        let mut near = sold(&tape, ChainSide::Call, set.clone());
        for step in OPEN..=second {
            near = near.to(&tape, step);
        }
        assert_eq!(
            far.book.as_of(second).legs(),
            near.book.as_of(second).legs(),
            "{second}"
        );
        let shown = |run: &Run| events(run, &tape, second);
        assert_eq!(shown(&far), shown(&near), "{second}");
    }
}

#[test]
fn a_level_short_of_its_mark_or_on_the_premium_waits_and_says_nothing() {
    let short = gone_while(RISEN - 1);
    let unknown = {
        let mut tape = gone_while(RISEN);
        tape.frames.get_mut(&(OPEN + 2)).unwrap().spot = None;
        tape
    };
    let on_premium = rules(risk(pct(5), json!(null)), json!(null));
    for (tape, set, exits) in [
        (&short, stopped(), vec![]),
        (&unknown, stopped(), vec![]),
        (
            &gone_while(RISEN),
            on_premium,
            vec![(1, OPEN + 6, BACK, ExitReason::Stop)],
        ),
    ] {
        let run = sold(tape, ChainSide::Call, set).to(tape, OPEN + 7);
        assert_eq!(run.exits(), exits);
        let kinds = events(&run, tape, OPEN + 7);
        assert!(
            kinds.iter().all(|event| event["kind"] == "exit"),
            "{kinds:?}"
        );
    }
}

#[test]
fn an_exit_that_waits_is_given_up_when_the_leg_s_rules_change_or_it_is_closed_by_hand() {
    let tape = gone_while(RISEN);
    let further = rules(risk(underlying(50_000), json!(null)), json!(null));
    for change in [None, Some(further)] {
        let mut run = sold(&tape, ChainSide::Call, stopped()).to(&tape, OPEN + 3);
        run.rules.set(1, OPEN + 3, change);
        let run = run.to(&tape, OPEN + 7);
        assert_eq!(run.exits(), []);
        assert_eq!(
            events(&run, &tape, OPEN + 2),
            [waits(OPEN + 2, "stop", RISEN)]
        );
    }
    let mut run = sold(&tape, ChainSide::Call, stopped()).to(&tape, OPEN + 3);
    run.book
        .place(
            &order(ChainSide::Call, crate::replay::rules::Side::Buy),
            OPEN + 3,
            10_500,
        )
        .unwrap();
    let run = run.to(&tape, OPEN + 7);
    assert_eq!(run.exits(), [(1, OPEN + 3, 10_500, ExitReason::Manual)]);
}

struct PricedLate<'t>(&'t Tape);

impl RuleMarket for PricedLate<'_> {
    fn walk(&self, asked: &Asked<'_>, second: u64) -> Walk {
        self.0.walk(asked, second)
    }

    fn spot_at(&self, second: u64) -> Option<i64> {
        self.0.spot_at(second)
    }

    fn fill(&self, _: &Instrument, _: u64) -> Result<i64, Refusal> {
        Ok(BACK)
    }
}

#[test]
fn a_leg_the_book_can_price_as_its_level_is_reached_exits_at_once_and_waits_for_nothing() {
    let tape = gone_while(RISEN);
    let mut run = sold(&tape, ChainSide::Call, stopped());
    let frames = run.frames.clone();
    run.rules
        .advance(&mut run.book, &PricedLate(&tape), &frames, OPEN + 7);
    assert_eq!(run.exits(), [(1, OPEN + 3, BACK, ExitReason::Stop)]);
    assert_eq!(events(&run, &tape, OPEN + 7), [exited(OPEN + 3, "stop")]);
}

struct PricedFrom<'t>(&'t Tape, u64);

impl RuleMarket for PricedFrom<'_> {
    fn walk(&self, asked: &Asked<'_>, second: u64) -> Walk {
        self.0.walk(asked, second)
    }

    fn spot_at(&self, second: u64) -> Option<i64> {
        self.0.spot_at(second)
    }

    fn fill(&self, instrument: &Instrument, second: u64) -> Result<i64, Refusal> {
        match second < self.1 {
            true => self.0.fill(instrument, OPEN + 2),
            false => Ok(BACK),
        }
    }
}

#[test]
fn an_exit_that_waits_leaves_in_the_same_frame_however_far_the_clock_is_moved() {
    let tape = gone_while(RISEN);
    let market = PricedFrom(&tape, OPEN + 4);
    let frames = [OPEN, OPEN + 1, OPEN + 2, OPEN + 7];
    for stops in [
        vec![OPEN + 9],
        vec![OPEN + 5, OPEN + 9],
        (OPEN..OPEN + 10).collect(),
    ] {
        let mut run = sold(&tape, ChainSide::Call, stopped());
        for to in &stops {
            run.rules.advance(&mut run.book, &market, &frames, *to);
        }
        assert_eq!(
            run.exits(),
            [(1, OPEN + 7, BACK, ExitReason::Stop)],
            "{stops:?}"
        );
    }
}

#[test]
fn a_minute_without_a_candle_of_the_leg_is_judged_on_the_underlying_s_and_so_is_its_close() {
    let mut tape = candles(&[[PREMIUM; 4], [1; 4], [1; 4], [BACK; 4], [BACK; 4]]);
    let spots = [
        [ENTERED; 4],
        [ENTERED, RISEN, ENTERED, ENTERED + 1],
        [ENTERED, RISEN, ENTERED, RISEN],
        [ENTERED; 4],
        [ENTERED; 4],
    ];
    for (at, (frame, spot)) in tape.frames.values_mut().zip(spots).enumerate() {
        frame.spot = Some(spot[3]);
        frame.spot_candle = Some(spot);
        frame.unpriced = at == 1 || at == 2;
    }
    let run = sold(&tape, ChainSide::Call, stopped()).to(&tape, OPEN + 240);
    assert_eq!(run.exits(), [(1, OPEN + 180, BACK, ExitReason::Stop)]);
    assert_eq!(
        events(&run, &tape, OPEN + 240)[0],
        waits(OPEN + 60, "stop", RISEN)
    );
    let readings = run
        .rules
        .readings_view(run.book.leg(1).unwrap(), OPEN + 240);
    assert_eq!(readings["stop"]["acted_ts"], json!((OPEN + 60) * 1_000));
    assert_eq!(readings["stop"]["close_ts"], json!(null));
}
