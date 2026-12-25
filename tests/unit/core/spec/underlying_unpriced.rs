use crate::backtest::support::edited;
use crate::results::events::Event;
use crate::results::fills::{FillReason, Side};
use crate::sim::book::Sim;
use crate::spec::document::Document;
use crate::spec::ohlc_bench::{ABOVE, BELOW, Bench, HIGHER, Judged, OPEN, PREMIUM, Priced, moment};
use serde_json::{Value, json};

const CALL: u16 = 0;
const PUT: u16 = 1;
const GONE: i64 = 0;
const LATER: i64 = 10_400;
const SPREAD: i64 = 5;
const LAST: usize = 4;

type Exit = (u64, u16, Side, i64, FillReason);
type Said = (u64, Option<u16>, Value);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fills {
    Touch,
    Ltp,
    Candles,
}

const EVERY_MODEL: [Fills; 3] = [Fills::Touch, Fills::Ltp, Fills::Candles];

fn underlying(paise: i64) -> Value {
    json!({ "type": "underlying", "value_paise": paise })
}

fn risked(edit: impl FnOnce(&mut Value)) -> Document {
    edited(|doc: &mut Value| {
        for leg in 0..2 {
            doc["legs"][leg]["reentry"] = Value::Null;
            doc["legs"][leg]["risk"]["stop_loss"] = Value::Null;
        }
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
        doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 25000", "max_entries": 1 });
        doc["exit_conditions"] = json!([]);
        edit(doc);
    })
}

fn stopped_call() -> Document {
    risked(|doc| doc["legs"][0]["risk"]["stop_loss"] = underlying(15_000))
}

fn walked(document: Document, after_entry: &[Priced], fills: Fills) -> (Vec<Exit>, Vec<Said>) {
    let flat = (BELOW, PREMIUM);
    let mut minutes = vec![[flat, flat, flat, (ABOVE, PREMIUM)]];
    minutes.extend(after_entry);
    let bench = Bench::quoted(document, &minutes, SPREAD);
    let (mut strategy, mut sim): (_, Sim<'_>) = match fills {
        Fills::Touch => (bench.strategy(Judged::Seconds), bench.touch_sim(1)),
        Fills::Ltp => (bench.strategy(Judged::Seconds), bench.sim()),
        Fills::Candles => (bench.strategy(Judged::EveryFrame), bench.candle_sim()),
    };
    let mut view = bench.view();
    strategy.open_expressions(&mut view);
    for second in bench.seconds.iter().copied() {
        view.advance(second);
        sim.fill_pending(&view, second);
        let mark = sim.mark(&view, second);
        strategy.step(&mut view, &mut sim, moment(second, mark.realised));
    }
    let exits = sim.fills().iter().filter(|fill| !fill.opens);
    let exits = exits
        .map(|fill| {
            let second = (fill.ts / 1_000) as u64;
            (second, fill.leg, fill.side, fill.fill_price, fill.reason)
        })
        .collect();
    let waits = |event: &&Event| event.kind == "exit_awaits_price";
    let said = strategy.events().iter().filter(waits);
    let said = said
        .map(|event| {
            let detail = serde_json::from_str(&event.detail).unwrap();
            ((event.ts / 1_000) as u64, event.leg, detail)
        })
        .collect();
    (exits, said)
}

fn waited(reason: &str, spot: i64) -> Value {
    json!({ "reason": reason, "spot_paise": spot })
}

fn bought_at(price: i64, fills: Fills) -> i64 {
    match fills {
        Fills::Touch => price + SPREAD,
        Fills::Ltp | Fills::Candles => price,
    }
}

fn sold_at(price: i64, fills: Fills) -> i64 {
    match fills {
        Fills::Touch => price - SPREAD,
        Fills::Ltp | Fills::Candles => price,
    }
}

fn gone_while(spot: i64) -> [Priced; 2] {
    let back = (ABOVE, LATER);
    [
        [(ABOVE, PREMIUM), (spot, GONE), (spot, GONE), (ABOVE, GONE)],
        [back; LAST],
    ]
}

#[test]
fn a_stop_on_the_underlying_reached_while_the_leg_has_no_price_closes_it_at_its_next_one() {
    for fills in EVERY_MODEL {
        let (exits, said) = walked(stopped_call(), &gone_while(HIGHER), fills);
        let price = bought_at(LATER, fills);
        assert_eq!(
            exits,
            [(OPEN + 135, CALL, Side::Buy, price, FillReason::StopLoss)],
            "{fills:?}"
        );
        let expected = (OPEN + 90, Some(CALL), waited("stop_loss", HIGHER));
        assert_eq!(said, [expected], "{fills:?}");
    }
}

#[test]
fn a_target_on_the_underlying_reached_while_the_leg_has_no_price_closes_it_at_its_next_one() {
    for fills in EVERY_MODEL {
        let targeted = risked(|doc| doc["legs"][1]["risk"]["target"] = underlying(15_000));
        let (exits, said) = walked(targeted, &gone_while(HIGHER), fills);
        let price = bought_at(LATER, fills);
        assert_eq!(
            exits,
            [(OPEN + 135, PUT, Side::Buy, price, FillReason::Target)],
            "{fills:?}"
        );
        let expected = (OPEN + 90, Some(PUT), waited("target", HIGHER));
        assert_eq!(said, [expected], "{fills:?}");
    }
}

fn trailed_call() -> Document {
    trailed(|_| {})
}

fn trailed(edit: impl FnOnce(&mut Value)) -> Document {
    risked(|doc| {
        doc["legs"][0]["action"] = json!("buy");
        doc["legs"][0]["risk"]["stop_loss"] = underlying(15_000);
        doc["legs"][0]["risk"]["trailing"] = json!({
            "x": { "type": "underlying", "value_paise": 10_000 },
            "y": { "type": "underlying", "value_paise": 10_000 }
        });
        edit(doc);
    })
}

#[test]
fn a_trail_on_the_underlying_reached_while_the_leg_has_no_price_closes_it_at_its_next_one() {
    let risen = (ABOVE + 20_000, 11_000);
    let minutes = [
        [
            (ABOVE, PREMIUM),
            risen,
            (ABOVE + 4_000, GONE),
            (ABOVE + 20_000, 10_900),
        ],
        [risen; LAST],
    ];
    for fills in EVERY_MODEL {
        let (exits, said) = walked(trailed_call(), &minutes, fills);
        let price = sold_at(10_900, fills);
        assert_eq!(
            exits,
            [(OPEN + 120, CALL, Side::Sell, price, FillReason::Trail)],
            "{fills:?}"
        );
        let expected = (OPEN + 105, Some(CALL), waited("trail", ABOVE + 4_000));
        assert_eq!(said, [expected], "{fills:?}");
    }
}

const RUN_UP: i64 = ABOVE + 20_000;
const BACK: (i64, i64) = (ABOVE + 4_000, 10_200);
const PULLED_BACK: [Priced; 2] = [[(ABOVE, PREMIUM), (RUN_UP, GONE), BACK, BACK], [BACK; LAST]];

#[test]
fn a_trail_on_the_underlying_follows_a_move_it_makes_while_the_leg_has_no_price() {
    for fills in EVERY_MODEL {
        let (exits, said) = walked(trailed_call(), &PULLED_BACK, fills);
        let price = sold_at(10_200, fills);
        let filled = match fills {
            Fills::Touch => OPEN + 120,
            Fills::Ltp | Fills::Candles => OPEN + 105,
        };
        assert_eq!(
            exits,
            [(filled, CALL, Side::Sell, price, FillReason::Trail)],
            "{fills:?}"
        );
        assert_eq!(said, [], "{fills:?}");
    }
}

#[test]
fn a_trail_moved_and_reached_while_the_leg_has_no_price_closes_it_at_its_next_one() {
    let minutes = [
        [
            (ABOVE, PREMIUM),
            (RUN_UP, GONE),
            (ABOVE + 4_000, GONE),
            (RUN_UP, 10_900),
        ],
        [(RUN_UP, 10_900); LAST],
    ];
    for fills in EVERY_MODEL {
        let (exits, said) = walked(trailed_call(), &minutes, fills);
        let price = sold_at(10_900, fills);
        assert_eq!(
            exits,
            [(OPEN + 120, CALL, Side::Sell, price, FillReason::Trail)],
            "{fills:?}"
        );
        let expected = (OPEN + 105, Some(CALL), waited("trail", ABOVE + 4_000));
        assert_eq!(said, [expected], "{fills:?}");
    }
}

#[test]
fn what_no_price_of_the_leg_moves_is_a_trail_that_has_not_started_or_is_on_its_premium() {
    let not_started = trailed(|doc| {
        doc["legs"][0]["risk"]["timed_trailing"] = json!({ "start_after": "10m" });
    });
    let on_premium = risked(|doc| {
        doc["legs"][0]["action"] = json!("buy");
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 1_500 });
        doc["legs"][0]["risk"]["trailing"] = json!({
            "x": { "type": "points", "value_paise": 100 },
            "y": { "type": "points", "value_paise": 100 }
        });
    });
    for fills in EVERY_MODEL {
        for document in [&not_started, &on_premium] {
            let (exits, said) = walked(document.clone(), &PULLED_BACK, fills);
            assert_eq!((exits, said), (vec![], vec![]), "{fills:?}");
        }
    }
}

#[test]
fn a_leg_with_no_price_whose_level_is_not_reached_waits_for_nothing_and_says_nothing() {
    let short_of_it = gone_while(ABOVE + 14_999);
    let no_spot = gone_while(GONE);
    let premium = risked(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 25 });
    });
    for fills in EVERY_MODEL {
        for (document, minutes) in [
            (stopped_call(), &short_of_it),
            (stopped_call(), &no_spot),
            (premium.clone(), &gone_while(HIGHER)),
        ] {
            let (exits, said) = walked(document, minutes, fills);
            assert_eq!((exits, said), (vec![], vec![]), "{fills:?}");
        }
    }
}

fn on_closes() -> Document {
    risked(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = underlying(15_000);
        doc["legs"][0]["risk"]["check_on"] = json!({ "type": "candle_close", "timeframe": "1m" });
    })
}

#[test]
fn on_a_bar_s_close_the_level_is_judged_where_the_leg_s_bar_would_have_closed() {
    let gone = (HIGHER, GONE);
    let back = (ABOVE, LATER);
    let minutes = [
        [(ABOVE, PREMIUM); LAST],
        [gone; LAST],
        [(ABOVE, GONE), back, back, back],
    ];
    for fills in EVERY_MODEL {
        let (exits, said) = walked(on_closes(), &minutes, fills);
        let price = bought_at(LATER, fills);
        assert_eq!(
            exits,
            [(OPEN + 210, CALL, Side::Buy, price, FillReason::StopLoss)],
            "{fills:?}"
        );
        let expected = (OPEN + 180, Some(CALL), waited("stop_loss", HIGHER));
        assert_eq!(said, [expected], "{fills:?}");
    }
}

#[test]
fn on_a_bar_s_close_a_level_passed_inside_the_bar_alone_is_not_reached() {
    let (gone, back) = ((ABOVE, GONE), (ABOVE, LATER));
    let inside = [(HIGHER, GONE), (HIGHER, GONE), (HIGHER, GONE), gone];
    let after = [(HIGHER, GONE), back, back, back];
    let entered = [(ABOVE, PREMIUM); LAST];
    for fills in EVERY_MODEL {
        let (exits, said) = walked(on_closes(), &[entered, inside, after], fills);
        assert_eq!((exits, said), (vec![], vec![]), "{fills:?}");
    }
}
