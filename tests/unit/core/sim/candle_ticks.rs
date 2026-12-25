use super::*;
use crate::archive::source::opens::take;
use crate::candles::scaled_days::{Scaled, write_day};
use crate::candles::share_scale::{ScaleTables, ShareScale};
use crate::candles::stock_price::StockPrices;
use crate::candles::support::{candle_fixtures, copied};
use crate::costs::ticks::{SaleTicks, TickRow, TickSource, kept_name};
use crate::exchange::Exchange;
use crate::results::floors::FillFloor;
use crate::results::trades::OptionType;
use crate::splits::{SplitKind, StockSplit};
use std::io::Write;
use time::macros::date;

fn idea_ce() -> Instrument {
    crate::sim::support::option("IDEA", OptionType::Ce, 800, date!(2026 - 11 - 24))
}

fn kept_idea(tick: &str) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let text = format!(
        "EXCH_ID,SEGMENT,INSTRUMENT,UNDERLYING_SYMBOL,SM_EXPIRY_DATE,STRIKE_PRICE,OPTION_TYPE,TICK_SIZE\nNSE,D,OPTSTK,IDEA,2026-11-24,8.00000,CE,{tick}\n"
    );
    let file = std::fs::File::create(folder.path().join(kept_name(context().date))).unwrap();
    let mut encoder = zstd::Encoder::new(file, 1).unwrap().auto_finish();
    encoder.write_all(text.as_bytes()).unwrap();
    folder
}

fn idea_sold_at_30(spot: Option<i64>, ticks: Option<&SaleTicks>) -> Day {
    sold_at_30(idea_ce(), context().date, spot, ticks)
}

fn sold_at_30(
    option: Instrument,
    date: time::Date,
    spot: Option<i64>,
    ticks: Option<&SaleTicks>,
) -> Day {
    let mut script = Script::default();
    candle(&mut script, option.clone(), 0, [40, 40, 30, 30]);
    candle(&mut script, option.clone(), 1, [30; 4]);
    if let Some(spot) = spot {
        script.spot_at(OPEN, spot);
    }
    let mut context = context();
    context.date = date;
    context.model = Model::Candle { slippage_paise: X };
    context.close_second = frame(9, 4);
    let mut sim = Sim::new(context, "IDEA", 1, 1).with_ticks(ticks);
    let close = frame(0, 4);
    script.at_now(close);
    sim.decide(
        &script,
        close,
        order(option, 0, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    walk(&mut sim, &mut script, close, frame(1, 2));
    sim.exit(&script, frame(1, 2), 0, FillReason::StopLoss)
        .unwrap();
    walk(&mut sim, &mut script, frame(1, 2), frame(1, 4));
    sim.close_day()
}

fn said(day: &Day) -> serde_json::Value {
    let floored = floors(day);
    assert_eq!(floored.len(), 1, "{floored:?}");
    floored[0].1.clone()
}

#[test]
fn an_nse_stock_option_under_an_underlying_below_250_rupees_floors_at_1_paisa_by_nse_rule() {
    let day = idea_sold_at_30(Some(800), None);
    assert_eq!(prices(&day), [(Side::Sell, 1), (Side::Buy, 30 + X as i64)]);
    let fill_id = day.fills[0].fill_id;
    let expected = serde_json::json!({
        "fill_id": fill_id,
        "unfloored_paise": 30 - 50,
        "tick_paise": 1,
        "tick_source": "nse_rule",
        "tick_note": "NSE's rule, its start date not known",
    });
    assert_eq!(said(&day), expected);
    let floor = FillFloor {
        tick_paise: 1,
        source: TickSource::NseRule,
    };
    assert_eq!(day.floors.get(&fill_id), Some(&floor));
    let bought = day.fills[1].fill_id;
    assert_eq!(day.floors.get(&bought), Some(&floor));
    assert_eq!(day.floors.len(), 2);
}

#[test]
fn an_nse_stock_option_from_an_underlying_of_250_rupees_floors_at_5_paise() {
    let day = idea_sold_at_30(Some(25_000), None);
    assert_eq!(prices(&day), [(Side::Sell, 5), (Side::Buy, 30 + X as i64)]);
    assert_eq!(said(&day)["tick_paise"], 5);
}

#[test]
fn dhan_s_tick_for_the_contract_on_its_day_wins_over_nse_rule() {
    let folder = kept_idea("1.0000");
    let ticks = SaleTicks::read(folder.path(), &[context().date], Exchange::Nse, "IDEA").unwrap();
    let day = idea_sold_at_30(Some(25_000), Some(&ticks));
    assert_eq!(prices(&day), [(Side::Sell, 1), (Side::Buy, 30 + X as i64)]);
    let detail = said(&day);
    assert_eq!(
        (detail["tick_paise"].clone(), detail["tick_source"].clone()),
        (1.into(), "dhan".into())
    );
    assert!(detail.get("tick_note").is_none());
}

fn m_and_m_prices() -> SaleTicks {
    let root = crate::candles::support::candle_fixtures().join("SIDS");
    SaleTicks::default().with_prices(StockPrices::of(&root, "M&M"))
}

#[test]
fn with_no_spot_at_the_decision_an_nse_stock_option_takes_the_stock_s_last_earlier_price() {
    let ticks = m_and_m_prices();
    let after = date!(2026 - 10 - 30);
    let day = sold_at_30(idea_ce(), after, None, Some(&ticks));
    assert_eq!(prices(&day), [(Side::Sell, 5), (Side::Buy, 30 + X as i64)]);
    let detail = said(&day);
    assert_eq!(
        (detail["tick_paise"].clone(), detail["tick_source"].clone()),
        (5.into(), "nse_rule".into())
    );
    assert_eq!(
        day.floors[&day.fills[0].fill_id].source,
        TickSource::NseRule
    );
    let index = sold_at_30(ce(), after, None, Some(&ticks));
    assert_eq!(said(&index)["tick_paise"], 5);
}

#[test]
fn with_no_price_of_the_stock_known_at_all_the_sale_floors_at_1_paisa_flagged() {
    for ticks in [None, Some(SaleTicks::default())] {
        let day = idea_sold_at_30(None, ticks.as_ref());
        assert_eq!(prices(&day), [(Side::Sell, 1), (Side::Buy, 30 + X as i64)]);
        let fill_id = day.fills[0].fill_id;
        let expected = serde_json::json!({
            "fill_id": fill_id,
            "unfloored_paise": 30 - 50,
            "tick_paise": 1,
            "tick_source": "unknown",
            "tick_note": "tick unknown: floored at 1 paisa",
        });
        assert_eq!(said(&day), expected);
        let floor = FillFloor {
            tick_paise: 1,
            source: TickSource::Unknown,
        };
        assert_eq!(day.floors.get(&fill_id), Some(&floor));
    }
    let index = sold_at_30(ce(), context().date, None, None);
    assert_eq!(said(&index)["tick_paise"], 5);
    assert_eq!(said(&index)["tick_source"], "nse_rule");
}

#[test]
fn a_sale_floored_for_want_of_a_known_scale_names_the_cause() {
    let (root, stock) = (tempfile::tempdir().unwrap(), "RELIANCE");
    let day = Scaled {
        date: date!(2024 - 10 - 25),
        cash: 148_850,
        future: Some((date!(2024 - 10 - 31), 298_000)),
        chain: None,
    };
    write_day(root.path(), stock, &day);
    let bonus = StockSplit {
        id: 1,
        symbol: stock.into(),
        first_day: date!(2024 - 10 - 28),
        new_shares: 2,
        old_shares: 1,
        kind: Some(SplitKind::Bonus),
        confirmed: true,
        event: None,
    };
    let share = ShareScale::of(root.path(), stock, &[bonus], ScaleTables::default());
    let prices = StockPrices::of(root.path(), stock);
    let ticks = SaleTicks::default().with_prices(prices).with_share(share);
    let day = sold_at_30(idea_ce(), date!(2026 - 10 - 28), None, Some(&ticks));
    let detail = said(&day);
    assert_eq!(detail["tick_source"], "unknown");
    let note = "tick unknown: floored at 1 paisa; RELIANCE: its last close is of 2024-10-25, before its 1:1 bonus of 2024-10-28; no future's price tells the scale of that close";
    assert_eq!(detail["tick_note"], note);
}

#[test]
fn a_future_s_tick_rounds_its_fills_and_never_floors_its_sale() {
    for key in ["FUT:NFO:NIFTY:2026-11-24", "SFUT:NFO:M&M:2026-11-24"] {
        let future = crate::sim::support::instrument(key);
        let (name, kind) = (future.key.name().to_string(), future.kind());
        let listed = TickRow {
            id: 1,
            underlying: name.clone(),
            instrument_kind: kind,
            tick_paise: 15,
            effective_from: date!(2026 - 09 - 01),
        };
        let ticks = SaleTicks::default().with_nse(&[listed], &name);
        let day = sold_at_30(future, context().date, None, Some(&ticks));
        assert_eq!(prices(&day), [(Side::Sell, -30), (Side::Buy, 90)], "{key}");
        assert!(floors(&day).is_empty(), "{:?}", floors(&day));
        let kept = FillFloor {
            tick_paise: 15,
            source: TickSource::Nse,
        };
        let recorded: Vec<FillFloor> = day.floors.values().copied().collect();
        assert_eq!(recorded, [kept; 2], "{key}");
    }
}

#[test]
fn a_futures_order_reads_no_equity_file() {
    let held = copied(&candle_fixtures().join("SIDS"));
    let root = held.path();
    let ticks = SaleTicks::default().with_prices(StockPrices::of(root, "M&M"));
    let future = crate::sim::support::instrument("FUT:NFO:M&M:2026-11-24");
    take(root);
    let day = sold_at_30(future, date!(2026 - 10 - 30), None, Some(&ticks));
    assert_eq!(day.fills.len(), 2);
    let read = take(root);
    let equity: u32 = read
        .iter()
        .filter(|(path, _)| path.starts_with("1MIN/EQUITY"))
        .map(|(_, count)| count.decodes())
        .sum();
    assert_eq!(equity, 0, "{read:?}");
}
