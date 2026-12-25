use super::*;
use crate::replay::book::{Contract, ExitReason, Instrument, ManualBook, Order};
use crate::replay::refusal::{NoPrice, Refusal};
use serde_json::json;
use ssp_core::archive::chain::columns::Side as ChainSide;
use ssp_core::costs::lots::Lot;
use ssp_core::instrument::of_day::option_key;
use ssp_core::spec::guard::Beside;
use ssp_core::spec::leg_rules::{RuledLeg, read_leg_rules};
use std::collections::BTreeMap;
use time::macros::date;

pub(super) const LOT: Lot = Lot {
    size: 65,
    verified: false,
    row: 1,
};
pub(super) const OPEN: u64 = 1_000;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Frame {
    pub(super) premium: i64,
    pub(super) unpriced: bool,
    pub(super) spot: Option<i64>,
    pub(super) delta: Option<f64>,
    pub(super) candle: Option<[i64; 4]>,
    pub(super) spot_candle: Option<[i64; 4]>,
}

#[derive(Debug, Default)]
pub(super) struct Tape {
    pub(super) frames: BTreeMap<u64, Frame>,
}

pub(super) fn walked(points: [i64; 4], high_first: bool) -> [i64; 4] {
    let [open, high, low, close] = points;
    match high_first {
        true => [open, high, low, close],
        false => [open, low, high, close],
    }
}

impl RuleMarket for Tape {
    fn walk(&self, asked: &Asked<'_>, second: u64) -> Walk {
        let Some(frame) = self.frames.get(&second) else {
            return Walk::default();
        };
        let spot = frame.spot.filter(|_| asked.spot);
        let delta = frame.delta.filter(|_| asked.delta);
        let priced = |premium: i64| (!frame.unpriced).then_some(premium);
        let Some(candle) = frame.candle else {
            return Walk {
                acting: vec![Point {
                    premium: priced(frame.premium),
                    beside: Beside { spot, delta },
                }],
                close: None,
            };
        };
        let premiums = walked(candle, asked.side == Side::Sell);
        let spots = frame.spot_candle.map(|spots| walked(spots, !asked.bullish));
        let acting = (0..4)
            .map(|point| Point {
                premium: priced(premiums[point]),
                beside: Beside {
                    spot: spots.map(|spots| spots[point]).filter(|_| asked.spot),
                    delta: delta.filter(|_| point == 3),
                },
            })
            .collect();
        let spot = frame.spot_candle.map(|spots| spots[3]);
        let close = Point {
            premium: priced(candle[3]),
            beside: Beside {
                spot: spot.filter(|_| asked.spot),
                delta,
            },
        };
        Walk {
            acting,
            close: Some(close),
        }
    }

    fn spot_at(&self, second: u64) -> Option<i64> {
        self.frames.range(..=second).next_back()?.1.spot
    }

    fn fill(&self, instrument: &Instrument, second: u64) -> Result<i64, Refusal> {
        let (at, frame) = self
            .frames
            .range(..=second)
            .next_back()
            .ok_or(Refusal::NoChain)?;
        let price = frame.candle.map_or(frame.premium, |candle| candle[3]);
        match frame.unpriced {
            false => Ok(price),
            true => Err(Refusal::NoPrice {
                instrument: *instrument,
                second: *at,
                why: NoPrice::NoTrade,
            }),
        }
    }
}

pub(super) fn instrument(side: ChainSide) -> Instrument {
    Instrument {
        expiry: date!(2026 - 11 - 03),
        contract: Contract::Option {
            side,
            strike_paise: 2_500_000,
        },
    }
}

pub(super) fn order(side: ChainSide, action: Side) -> Order {
    let instrument = instrument(side);
    Order {
        instrument,
        key: option_key("NIFTY", instrument.expiry, 2_500_000, side).unwrap(),
        side: action,
        lots: 1,
        lot: LOT,
    }
}

pub(super) fn rules(risk: serde_json::Value, reentry: serde_json::Value) -> RuleSet {
    let text = json!({ "risk": risk, "reentry": reentry });
    let read = read_leg_rules(&text.to_string(), RuledLeg { option: true });
    RuleSet {
        rules: read.unwrap(),
        text,
    }
}

pub(super) fn risk(stop: serde_json::Value, target: serde_json::Value) -> serde_json::Value {
    json!({ "stop_loss": stop, "target": target, "check_on": { "type": "ltp" } })
}

pub(super) fn pct(value: i64) -> serde_json::Value {
    json!({ "type": "pct", "value": value })
}

pub(super) fn tape(premiums: &[i64]) -> Tape {
    let frames = premiums.iter().enumerate().map(|(at, premium)| {
        let frame = Frame {
            premium: *premium,
            ..Frame::default()
        };
        (OPEN + at as u64, frame)
    });
    Tape {
        frames: frames.collect(),
    }
}

pub(super) struct Run {
    pub(super) book: ManualBook,
    pub(super) rules: Rules,
    pub(super) frames: Vec<u64>,
}

pub(super) fn sold(tape: &Tape, side: ChainSide, set: RuleSet) -> Run {
    let mut book = ManualBook::default();
    let entry = tape.frames[&OPEN].premium;
    book.place(&order(side, Side::Sell), OPEN, entry).unwrap();
    let mut rules = Rules::default();
    rules.set(1, OPEN, Some(set));
    Run {
        book,
        rules,
        frames: tape.frames.keys().copied().collect(),
    }
}

impl Run {
    pub(super) fn to(mut self, tape: &Tape, second: u64) -> Self {
        self.rules
            .advance(&mut self.book, tape, &self.frames, second);
        self
    }

    pub(super) fn exits(&self) -> Vec<(u16, u64, i64, ExitReason)> {
        let legs = self.book.legs().iter();
        legs.flat_map(|leg| {
            let exits = leg.exits.iter();
            exits.map(|exit| (leg.id, exit.second, exit.price_paise, exit.reason))
        })
        .collect()
    }
}

#[test]
fn a_stop_reached_on_a_second_exits_at_the_book_s_price_one_second_later() {
    let tape = tape(&[10_000, 11_000, 12_600, 13_000, 12_000]);
    let run = sold(
        &tape,
        ChainSide::Call,
        rules(risk(pct(25), json!(null)), json!(null)),
    );
    let run = run.to(&tape, OPEN + 4);
    assert_eq!(run.exits(), [(1, OPEN + 3, 13_000, ExitReason::Stop)]);
}

#[test]
fn a_leg_with_no_rules_or_a_price_short_of_its_level_is_left_open() {
    let tape = tape(&[10_000, 11_000, 12_400, 12_000]);
    let run = sold(
        &tape,
        ChainSide::Call,
        rules(risk(pct(25), json!(null)), json!(null)),
    );
    assert_eq!(run.to(&tape, OPEN + 3).exits(), []);
}

#[test]
fn a_seek_back_shows_the_book_as_playing_forward_to_that_second_does() {
    let tape = tape(&[10_000, 11_000, 12_600, 13_000, 9_900, 9_000, 9_500]);
    let set = rules(
        risk(pct(25), json!(null)),
        json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 }),
    );
    let far = sold(&tape, ChainSide::Call, set.clone()).to(&tape, OPEN + 6);
    for second in OPEN..=OPEN + 6 {
        let near = sold(&tape, ChainSide::Call, set.clone()).to(&tape, second);
        let (far_book, near_book) = (far.book.as_of(second), near.book.as_of(second));
        assert_eq!(far_book.legs(), near_book.legs(), "{second}");
        let root = far.book.leg(1).unwrap();
        let (far_state, near_state) = (
            far.rules.state_view(root, second, &tape),
            near.rules.state_view(root, second, &tape),
        );
        assert_eq!(far_state, near_state, "{second}");
    }
}

#[test]
fn a_re_entry_at_cost_waits_for_the_first_fill_and_counts_against_its_most() {
    let tape = tape(&[
        10_000, 12_600, 12_700, 10_500, 9_900, 9_800, 12_600, 13_000, 9_000,
    ]);
    let set = rules(
        risk(pct(25), json!(null)),
        json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 }),
    );
    let run = sold(&tape, ChainSide::Call, set).to(&tape, OPEN + 8);
    assert_eq!(
        run.exits(),
        [
            (1, OPEN + 2, 12_700, ExitReason::Stop),
            (2, OPEN + 7, 13_000, ExitReason::Stop),
        ]
    );
    let again = run.book.leg(2).unwrap();
    assert_eq!(
        (again.entry_second, again.entry_paise, again.side),
        (OPEN + 5, 9_800, Side::Sell)
    );
    assert_eq!(
        again.made_by.map(|made| (made.root, made.reentry)),
        Some((1, 1))
    );
    let state = run
        .rules
        .state_view(run.book.leg(1).unwrap(), OPEN + 8, &tape);
    assert_eq!(state["reentries"], json!(1));
    assert_eq!(state["reentries_left"], json!(0));
    assert_eq!(run.book.legs().len(), 2);
}

#[test]
fn a_trailing_stop_tightens_with_the_best_move_and_never_loosens() {
    let premiums = [10_000, 9_000, 8_000, 8_500, 9_000, 10_100, 10_300];
    let tape = tape(&premiums);
    let trailing = json!({
        "stop_loss": pct(20), "target": null, "check_on": { "type": "ltp" },
        "trailing": { "x": { "type": "points", "value_paise": 1_000 }, "y": { "type": "points", "value_paise": 1_000 } }
    });
    let run = sold(&tape, ChainSide::Call, rules(trailing, json!(null))).to(&tape, OPEN + 6);
    let root = run.book.leg(1).unwrap();
    let stops: Vec<f64> = (OPEN..=OPEN + 4)
        .map(|second| {
            run.rules.state_view(root, second, &tape)["stop_paise"]
                .as_f64()
                .unwrap()
        })
        .collect();
    assert_eq!(stops, [12_000.0, 11_000.0, 10_000.0, 10_000.0, 10_000.0]);
    assert_eq!(run.exits(), [(1, OPEN + 6, 10_300, ExitReason::Trail)]);
}

#[test]
fn an_underlying_stop_exits_a_sold_call_when_the_spot_rises_by_its_move() {
    let mut tape = tape(&[10_000, 10_100, 10_200, 10_300]);
    for (at, spot) in [
        (0, 2_500_000),
        (1, 2_510_000),
        (2, 2_520_000),
        (3, 2_521_000),
    ] {
        tape.frames.get_mut(&(OPEN + at)).unwrap().spot = Some(spot);
    }
    let stop = json!({ "type": "underlying", "value_paise": 20_000 });
    let run = sold(
        &tape,
        ChainSide::Call,
        rules(risk(stop, json!(null)), json!(null)),
    );
    assert_eq!(
        run.to(&tape, OPEN + 3).exits(),
        [(1, OPEN + 3, 10_300, ExitReason::Stop)]
    );
}

#[test]
fn a_bought_put_takes_its_delta_target_and_an_unknown_delta_never_does() {
    let mut tape = tape(&[10_000, 10_400, 10_800, 11_000]);
    for (at, delta) in [(1, Some(-0.55)), (2, None), (3, Some(-0.61))] {
        tape.frames.get_mut(&(OPEN + at)).unwrap().delta = delta;
    }
    let mut book = ManualBook::default();
    book.place(&order(ChainSide::Put, Side::Buy), OPEN, 10_000)
        .unwrap();
    let mut rules_held = Rules::default();
    let target = json!({ "type": "delta", "value": 0.6 });
    rules_held.set(1, OPEN, Some(rules(risk(json!(null), target), json!(null))));
    let frames: Vec<u64> = tape.frames.keys().copied().collect();
    rules_held.advance(&mut book, &tape, &frames, OPEN + 2);
    assert!(book.leg(1).unwrap().exits.is_empty());
    rules_held.advance(&mut book, &tape, &frames, OPEN + 4);
    let exits = &book.leg(1).unwrap().exits;
    assert_eq!(
        (exits[0].second, exits[0].reason),
        (OPEN + 4, ExitReason::Target)
    );
}

pub(super) fn candles(minutes: &[[i64; 4]]) -> Tape {
    let frames = minutes.iter().enumerate().map(|(at, candle)| {
        let frame = Frame {
            premium: candle[3],
            candle: Some(*candle),
            ..Frame::default()
        };
        (OPEN + 60 * at as u64, frame)
    });
    Tape {
        frames: frames.collect(),
    }
}

#[test]
fn a_minute_reaching_both_levels_counts_as_the_stop_and_the_close_reads_neither() {
    let tape = candles(&[[10_000; 4], [10_000, 12_600, 7_900, 10_100], [10_100; 4]]);
    let set = rules(risk(pct(25), pct(20)), json!(null));
    let run = sold(&tape, ChainSide::Call, set).to(&tape, OPEN + 120);
    assert_eq!(run.exits(), [(1, OPEN + 61, 10_100, ExitReason::Stop)]);
    let leg = run.book.leg(1).unwrap();
    let readings = run.rules.readings_view(leg, OPEN + 120);
    assert_eq!(readings["stop"]["acted_ts"], json!((OPEN + 60) * 1_000));
    assert_eq!(readings["stop"]["close_ts"], json!(null));
    assert_eq!(readings["target"]["close_ts"], json!(null));
}

#[test]
fn the_close_reading_names_the_minute_a_close_passed_the_level() {
    let minutes = [
        [10_000; 4],
        [10_000, 11_000, 9_800, 10_500],
        [10_500, 12_800, 10_400, 12_700],
        [12_700; 4],
    ];
    let tape = candles(&minutes);
    let run = sold(
        &tape,
        ChainSide::Call,
        rules(risk(pct(25), json!(null)), json!(null)),
    );
    let run = run.to(&tape, OPEN + 180);
    let leg = run.book.leg(1).unwrap();
    let readings = run.rules.readings_view(leg, OPEN + 180);
    assert_eq!(readings["stop"]["acted_ts"], json!((OPEN + 120) * 1_000));
    assert_eq!(readings["stop"]["close_ts"], json!((OPEN + 120) * 1_000));
}
