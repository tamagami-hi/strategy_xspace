use super::*;
use crate::archive::support::fixtures;
use crate::metrics::joint::RunFiles;
use crate::metrics::support::{per_side, side};
use crate::metrics::trade_figures::trade_figures;
use crate::metrics::trades::{position_metrics, trade_metrics};
use crate::metrics::value::{NANO_PER_PAISA, Value, nano_to_paise};
use crate::results::support::trade;
use crate::results::trades::Trade;
use crate::results::view::ViewTrade;
use serde_json::{Value as Json, json};
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const NEXT_DAY: Date = date!(2026 - 10 - 30);
const OPEN_MS: i64 = 1_793_158_200_000;
const MINUTE_MS: i64 = 60_000;

fn at(minutes: i64) -> i64 {
    OPEN_MS + minutes * MINUTE_MS
}

fn leg_trade(trade_id: u32, leg: u16, entry: i64, exit: Option<i64>, net: i128) -> ViewTrade {
    let kept = Trade {
        trade_id,
        leg,
        entry_ts: entry,
        exit_ts: exit,
        entry_date: DAY,
        net_pnl: Some(net * NANO_PER_PAISA),
        holding_seconds: exit.and_then(|exit| i32::try_from((exit - entry) / 1_000).ok()),
        entry_fill_id: trade_id * 2,
        exit_fill_id: exit.map(|_| trade_id * 2 + 1),
        ..trade(trade_id)
    };
    ViewTrade {
        trade: kept,
        pct_slippage: None,
    }
}

fn counted(trades: &[ViewTrade], books: &Books) -> Positions {
    positions(trades, books, &RunFiles::none())
}

fn put_and_call() -> Books {
    let legs = [("pe_short", "PE", "sell"), ("ce_short", "CE", "sell")];
    let sides = vec![
        side("spot < 1", &["pe_short"]),
        side("spot > 1", &["ce_short"]),
    ];
    per_side(&legs, sides, |_| {})
}

#[test]
fn a_straddle_with_a_leg_re_entry_is_one_position_from_its_first_entry_to_its_last_exit() {
    let trades = [
        leg_trade(1, 0, at(5), Some(at(45)), -1_500),
        leg_trade(2, 1, at(5), Some(at(360)), 4_000),
        leg_trade(3, 0, at(90), Some(at(360)), 700),
    ];
    let found = counted(&trades, &Books::one());
    assert_eq!(found.rows.len(), 1);
    assert_eq!(numbered(&trades, &Books::one()), vec![1, 1, 1]);
    let only = &found.rows[0];
    assert_eq!((only.position, only.book, only.legs), (1, 0, 3));
    assert_eq!((only.entry_ts, only.exit_ts), (at(5), Some(at(360))));
    assert_eq!(only.net_pnl, Some(3_200 * NANO_PER_PAISA));
    assert_eq!(only.holding_seconds, Some(355 * 60));
    assert_eq!(found.legs, 3);
}

#[test]
fn with_books_per_side_a_put_and_its_call_are_two_positions_and_in_one_shared_book_one() {
    let trades = [
        leg_trade(1, 0, at(5), Some(at(120)), -900),
        leg_trade(2, 1, at(60), Some(at(200)), 2_500),
    ];
    let sides = counted(&trades, &put_and_call());
    assert_eq!(sides.rows.len(), 2);
    let books: Vec<u16> = sides.rows.iter().map(|row| row.book).collect();
    assert_eq!(books, vec![0, 1]);
    assert_eq!(numbered(&trades, &put_and_call()), vec![1, 2]);
    let shared = counted(&trades, &Books::one());
    assert_eq!(shared.rows.len(), 1);
    assert_eq!(shared.rows[0].net_pnl, Some(1_600 * NANO_PER_PAISA));
}

#[test]
fn an_exit_and_an_entry_in_the_same_second_of_one_book_are_two_positions() {
    let trades = [
        leg_trade(1, 0, at(5), Some(at(60)), 1_000),
        leg_trade(2, 1, at(60), Some(at(90)), -400),
        leg_trade(3, 0, at(60), Some(at(120)), 300),
    ];
    let found = counted(&trades, &Books::one());
    assert_eq!(numbered(&trades, &Books::one()), vec![1, 2, 2]);
    assert_eq!(found.rows[1].legs, 2);
    assert_eq!(found.rows[1].entry_ts, at(60));
}

#[test]
fn a_leg_with_no_exit_holds_its_book_to_the_end_of_its_day_only() {
    let mut next = leg_trade(3, 0, at(10), Some(at(20)), 50);
    next.trade.entry_date = NEXT_DAY;
    next.trade.entry_ts = at(24 * 60 + 10);
    next.trade.exit_ts = Some(at(24 * 60 + 20));
    let trades = [
        leg_trade(1, 0, at(5), None, 0),
        leg_trade(2, 1, at(30), Some(at(40)), 100),
        next,
    ];
    let found = counted(&trades, &Books::one());
    assert_eq!(numbered(&trades, &Books::one()), vec![1, 1, 2]);
    assert_eq!(found.rows[0].exit_ts, None);
    assert_eq!(found.rows[0].holding_seconds, None);
}

#[test]
fn a_lazy_leg_is_in_the_book_of_the_side_whose_leg_opens_it() {
    let legs = [("pe_short", "PE", "sell"), ("ce_short", "CE", "sell")];
    let sides = vec![
        side("spot < 1", &["pe_short"]),
        side("spot > 1", &["ce_short"]),
    ];
    let books = per_side(&legs, sides, |doc| {
        let mut lazy = doc["legs"][0].clone();
        lazy["id"] = json!("ce_hedge");
        lazy["action"] = json!("buy");
        doc["lazy_legs"] = json!([lazy]);
        doc["legs"][1]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 30 });
        doc["legs"][1]["on_stop_loss"] = json!({ "open_lazy": ["ce_hedge"] });
    });
    assert_eq!(
        (books.of_leg(0), books.of_leg(1), books.of_leg(2)),
        (0, 1, 1)
    );
    assert_eq!(Books::one().of_leg(2), 0);
}

#[test]
fn a_single_leg_strategy_s_positions_are_its_trades_field_for_field() {
    let trades = [
        leg_trade(1, 0, at(5), Some(at(45)), -1_500),
        leg_trade(2, 0, at(90), Some(at(300)), 2_100),
    ];
    let found = counted(&trades, &Books::one());
    assert_eq!(found.rows.len(), 2);
    for (row, viewed) in found.rows.iter().zip(&trades) {
        let leg = &viewed.trade;
        assert_eq!((row.entry_ts, row.exit_ts), (leg.entry_ts, leg.exit_ts));
        assert_eq!((row.mae, row.mfe), (Some(leg.mae), Some(leg.mfe)));
        assert_eq!(row.holding_seconds, leg.holding_seconds);
        assert_eq!((row.net_pnl, row.gross_pnl), (leg.net_pnl, leg.gross_pnl));
        assert_eq!(
            (row.charges, row.spread_slippage),
            (leg.charges, leg.spread_slippage)
        );
        assert_eq!(
            (row.dte, row.entry_date, row.legs),
            (leg.dte, leg.entry_date, 1)
        );
    }
    assert_eq!(found.unjoined, None);
}

fn operator_run() -> Vec<ViewTrade> {
    let path = fixtures().join("examples/positions/run-01a239b9-trades.json");
    let text = std::fs::read_to_string(path).unwrap();
    let kept: Json = serde_json::from_str(&text).unwrap();
    let whole = |row: &Json, key: &str| row[key].as_i64().unwrap();
    let nano = |row: &Json, key: &str| row[key].as_str().unwrap().parse::<i128>().unwrap();
    kept["trades"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let id = whole(row, "trade_id") as u32;
            let entry_date = Date::parse(
                row["entry_date"].as_str().unwrap(),
                time::macros::format_description!("[year]-[month]-[day]"),
            )
            .unwrap();
            let kept = Trade {
                trade_id: id,
                leg: whole(row, "leg") as u16,
                entry_ts: whole(row, "entry_ts"),
                exit_ts: row["exit_ts"].as_i64(),
                entry_date,
                dte: row["dte"].as_i64().map(|dte| dte as i16),
                gross_pnl: row["gross_pnl"].as_i64(),
                spread_slippage: row["spread_slippage"].as_i64(),
                charges: Some(nano(row, "charges_nano")),
                net_pnl: Some(nano(row, "net_pnl_nano")),
                mae: whole(row, "mae"),
                mfe: whole(row, "mfe"),
                holding_seconds: row["holding_seconds"].as_i64().map(|held| held as i32),
                entry_fill_id: whole(row, "entry_fill_id") as u32,
                exit_fill_id: row["exit_fill_id"].as_i64().map(|id| id as u32),
                ..trade(id)
            };
            ViewTrade {
                trade: kept,
                pct_slippage: None,
            }
        })
        .collect()
}

fn spike_pair() -> Books {
    let legs = [
        ("pe_short", "PE", "sell"),
        ("pe_hedge", "PE", "buy"),
        ("ce_short", "CE", "sell"),
        ("ce_hedge", "CE", "buy"),
    ];
    let sides = vec![
        side("spot < 1", &["pe_short", "pe_hedge"]),
        side("spot > 1", &["ce_short", "ce_hedge"]),
    ];
    per_side(&legs, sides, |_| {})
}

fn real(metric: &crate::metrics::value::Metric) -> f64 {
    match metric.value {
        Some(Value::Real(value)) => value,
        Some(Value::Whole(value)) => value as f64,
        None => panic!("{metric:?} is unknown"),
    }
}

#[test]
fn the_operator_s_spike_pair_counts_70_positions_41_won_where_its_legs_count_140() {
    let trades = operator_run();
    let by_leg = trade_metrics(&trades);
    assert_eq!(real(&by_leg.trades), 140.0);
    assert_eq!(real(&by_leg.win_rate), 0.45);
    let found = counted(&trades, &spike_pair());
    let books: Vec<u16> = found.rows.iter().map(|row| row.book).collect();
    assert_eq!(found.rows.len(), 70);
    assert_eq!(books.iter().filter(|book| **book == 0).count(), 50);
    assert_eq!(books.iter().filter(|book| **book == 1).count(), 20);
    assert!(found.rows.iter().all(|row| row.legs == 2));
    let by_position = position_metrics(&found.rows);
    assert_eq!(real(&by_position.trades), 70.0);
    assert_eq!(real(&by_position.win_rate), 41.0 / 70.0);
    let figures = trade_figures(&found);
    let factor = real(&figures.profit_factor);
    assert!((factor - 2.830_375_573_118_048).abs() < 1e-12, "{factor}");
    let worst = found
        .rows
        .iter()
        .filter_map(|row| row.net_pnl)
        .min()
        .unwrap();
    assert_eq!(real(&figures.largest_loss_trade), nano_to_paise(worst));
    assert!((real(&figures.largest_loss_trade) + 268_660.540_268_3).abs() < 1e-3);
    let p50 = real(&figures.mc_max_drawdown_p50);
    assert!((p50 - 528_662.086_400_2).abs() < 1e-6, "{p50}");
}

#[test]
fn a_position_s_lots_are_its_legs_and_a_missing_fill_says_why() {
    let trades = [
        leg_trade(1, 0, at(5), Some(at(60)), 100),
        leg_trade(2, 1, at(5), Some(at(60)), 50),
    ];
    let opening = |fill_id: u32, lots: i32| Fill {
        lots,
        ..crate::results::support::fill(fill_id)
    };
    let lots_with = |fills: &[Fill]| {
        let files = RunFiles {
            fills,
            ..RunFiles::none()
        };
        positions(&trades, &Books::one(), &files).lots
    };
    assert_eq!(lots_with(&[opening(2, 1), opening(4, 1)]), Ok(1));
    assert_eq!(lots_with(&[opening(2, 1)]), Err(LOTS_UNFILLED));
    let files = RunFiles {
        fills: &[opening(2, 1)],
        ..RunFiles::none()
    };
    let unfilled = positions(&trades, &Books::one(), &files);
    let figures = crate::metrics::counted::counted(&[], &unfilled, false);
    assert_eq!(
        figures.net_pnl_per_lot.cause.as_deref(),
        Some(LOTS_UNFILLED)
    );
}

#[test]
fn a_mixed_lot_position_counts_its_whole_copies_and_its_per_lot_figure_is_known() {
    let trades = [
        leg_trade(1, 0, at(5), Some(at(60)), 100),
        leg_trade(2, 1, at(5), Some(at(60)), 50),
    ];
    let opening = |fill_id: u32, lots: i32| Fill {
        lots,
        ..crate::results::support::fill(fill_id)
    };
    let counted_with = |first: i32, second: i32| {
        let fills = [opening(2, first), opening(4, second)];
        let files = RunFiles {
            fills: &fills,
            ..RunFiles::none()
        };
        positions(&trades, &Books::one(), &files)
    };
    for (first, second, copies) in [(1, 2, 1), (2, 4, 2), (2, 3, 1), (1, 1, 1), (3, 3, 3)] {
        let found = counted_with(first, second);
        assert_eq!(found.lots, Ok(copies), "{first}:{second}");
        let figures = crate::metrics::counted::counted(&[], &found, false);
        assert_eq!(figures.net_pnl_per_lot.cause, None, "{first}:{second}");
        assert_eq!(figures.net_pnl_per_lot.n, copies as u64, "{first}:{second}");
    }
}
