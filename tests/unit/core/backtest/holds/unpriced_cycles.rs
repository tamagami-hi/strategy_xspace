use super::support::{gross, ms};
use super::unpriced_legs::two_books;
use super::unpriced_support::*;
use crate::adjust::view::{Run, Stored, adjust_without};
use crate::backtest::days::Simulated;
use crate::backtest::left_out::{counted_events, counted_fills, left_out_trades};
use crate::results::daily::{DailyRow, DayStatus};
use crate::results::events::Event;
use crate::results::settings::Settings;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const LEVELS: [i64; 6] = [10_000, 10_300, 9_800, 10_500, 10_100, 9_900];

fn level(day: Date) -> i64 {
    let place = WEEK.iter().position(|held| *held == day);
    LEVELS[place.unwrap_or(0)]
}

fn gone_on(gone: Date) -> impl Fn(Date, Time) -> Priced {
    move |day, _| Priced {
        call: (day != gone).then_some(level(day)),
        ..QUIET
    }
}

fn overnight_but(excluded: &[Date]) -> Document {
    let excluded: Vec<String> = excluded.iter().map(Date::to_string).collect();
    overnight("09:20:00", "09:16:00", |doc| {
        doc["overall_risk"] = Value::Null;
        doc["filters"]["excluded_dates"] = json!(excluded);
    })
}

fn known(rows: &[DailyRow]) -> Vec<&DailyRow> {
    rows.iter().filter(|row| !row.status.is_gap()).collect()
}

#[test]
fn the_days_the_trades_and_the_equity_agree_wherever_the_unpriced_exit_falls() {
    let document = overnight_but(&WEEK[5..]);
    let priced = |gone: Date| ran(&bench_of(&WEEK, gone_on(gone)), &document, WEEK[0], WEEK[5]);
    for (place, gone) in WEEK.iter().enumerate().skip(1) {
        let out = priced(*gone);
        assert_eq!(unpriced(&out).len(), 1, "{gone}");
        assert_eq!(left_out(&out, &document).len(), 1, "{gone}");
        let total = agreed_total(&out, &document);
        assert_ne!(total, 0, "{gone}");
        let lost: Vec<Date> = out
            .days
            .iter()
            .filter(|day| day.is_lost())
            .map(|day| day.date)
            .collect();
        let shared = place > 1;
        let wanted = &WEEK[if shared { place } else { place - 1 }..=place];
        assert_eq!(lost, wanted, "{gone}");
    }
}

#[test]
fn a_spoiled_position_leaves_the_run_as_if_it_had_never_been_taken() {
    let bench = bench_of(&WEEK, gone_on(WEEK[3]));
    let taken = overnight_but(&WEEK[5..]);
    let never = overnight_but(&[WEEK[2], WEEK[5]]);
    let whole = ran(&bench, &taken, WEEK[0], WEEK[5]);
    let without = ran(&bench, &never, WEEK[0], WEEK[5]);
    assert_eq!(whole.days[3].status, DayStatus::NoData);
    assert_eq!(without.days[3].gross_pnl, Some(0));
    for place in [0, 1, 2, 4, 5] {
        assert_eq!(whole.days[place], without.days[place], "{}", WEEK[place]);
    }
    let priced = |out: &Simulated, document: &Document| -> Vec<(i64, Option<i64>, Option<i64>)> {
        let trades = kept_trades(out, document).into_iter();
        trades
            .map(|trade| (trade.entry_ts, trade.exit_ts, trade.gross_pnl))
            .collect()
    };
    assert_eq!(priced(&whole, &taken), priced(&without, &never));
    assert_eq!(agreed_total(&whole, &taken), agreed_total(&without, &never));
    let drawn = |out: &Simulated| -> Vec<(i64, i64)> {
        let decided = ms(WEEK[2], time!(09:20));
        let kept = out.equity.iter().filter(|point| {
            (point.date != WEEK[2] || point.ts <= decided) && point.date != WEEK[3]
        });
        kept.map(|point| (point.ts, point.equity)).collect()
    };
    assert_eq!(drawn(&whole), drawn(&without));
}

#[test]
fn a_cycle_beside_a_spoiled_one_keeps_its_day_its_trade_and_its_charges() {
    let document = overnight_but(&WEEK[5..]);
    let out = ran(
        &bench_of(&WEEK, gone_on(WEEK[3])),
        &document,
        WEEK[0],
        WEEK[5],
    );
    let shared = &out.days[2];
    let exit = out
        .fills
        .iter()
        .find(|fill| fill.date == WEEK[2] && !fill.opens)
        .unwrap();
    let marked = (level(WEEK[1]) - (level(WEEK[2]) + 10)) * LOT;
    assert_eq!((shared.status, shared.trades), (DayStatus::Traded, 1));
    assert_eq!(shared.gross_pnl, Some(marked));
    assert_eq!(shared.spread_slippage, exit.spread_slippage);
    assert_eq!((shared.first_entry_ts, shared.vix_entry), (None, None));
    let own = exit.charges.total().unwrap();
    let paise = own.div_euclid(1_000_000_000) + 1;
    assert_eq!(shared.charges.map(i128::from), Some(paise));
}

#[test]
fn the_view_books_a_shared_day_and_the_whole_run_as_the_run_does() {
    let document = overnight_but(&WEEK[5..]);
    let out = ran(
        &bench_of(&WEEK, gone_on(WEEK[3])),
        &document,
        WEEK[0],
        WEEK[5],
    );
    let gone = left_out_trades(&left_out(&out, &document));
    let stored = Stored {
        fills: &out.fills,
        trades: &out.trades,
        days: &out.days,
        path: &out.path,
    };
    let run = Run {
        intraday: false,
        ..crate::adjust::support::run(true)
    };
    let view = adjust_without(&stored, &Settings::default(), &run, &gone);
    for (viewed, row) in view.days.iter().zip(&out.days) {
        assert_eq!(viewed.day, *row, "{}", row.date);
        assert_eq!(viewed.kept, !row.is_lost(), "{}", row.date);
    }
    let kept: Vec<u32> = kept_trades(&out, &document)
        .iter()
        .map(|trade| trade.trade_id)
        .collect();
    let shown: Vec<u32> = view.trades.iter().map(|held| held.trade.trade_id).collect();
    assert_eq!(shown, kept);
    assert!(view.trades.iter().all(|held| held.trade.net_pnl.is_some()));
    let slipped = Settings {
        slippage_pct_ppb: Some(5_000_000),
        ..Settings::default()
    };
    let slipped = adjust_without(&stored, &slipped, &run, &gone);
    let of_days: i64 = slipped.days.iter().filter_map(|day| day.pct_slippage).sum();
    let of_trades = slipped.trades.iter().map(|held| held.pct_slippage.unwrap());
    let of_trades: i128 = of_trades.sum::<i128>() / 1_000_000_000;
    assert_eq!(i128::from(of_days), of_trades);
}

#[test]
fn the_fills_and_the_events_that_count_are_those_of_the_kept_cycles() {
    let document = overnight_but(&WEEK[5..]);
    let out = ran(
        &bench_of(&WEEK, gone_on(WEEK[3])),
        &document,
        WEEK[0],
        WEEK[5],
    );
    let cycles = left_out(&out, &document);
    let gone = left_out_trades(&cycles);
    let fills = counted_fills(out.fills.clone(), &out.trades, &gone);
    assert_eq!(fills.len(), out.fills.len() - 1);
    let on_shared = fills.iter().filter(|fill| fill.date == WEEK[2]);
    assert!(on_shared.map(|fill| fill.opens).eq([false]));
    let orders = |events: &[Event]| -> Vec<i64> {
        let orders = events.iter().filter(|event| event.kind == "order");
        orders.map(|event| event.ts).collect()
    };
    let spoiled = [ms(WEEK[2], time!(09:20)), ms(WEEK[3], time!(09:16))];
    let mut wanted = orders(&out.events);
    assert!(spoiled.iter().all(|ts| wanted.contains(ts)));
    wanted.retain(|ts| !spoiled.contains(ts));
    assert_eq!(orders(&counted_events(out.events.clone(), &cycles)), wanted);
}

#[test]
fn the_event_names_what_was_left_out_a_loss_included() {
    let fallen = 12_000;
    let bench = bench_of(&WEEK[..3], |day, clock| Priced {
        call: match (day == WEEK[1], clock >= time!(10:00)) {
            (true, _) => None,
            (_, true) => Some(fallen),
            _ => Some(LTP),
        },
        ..QUIET
    });
    let document = overnight_but(&WEEK[1..3]);
    let out = ran(&bench, &document, WEEK[0], WEEK[2]);
    let paise = (LTP - 10 - fallen) * LOT;
    let marked = ms(WEEK[0], time!(15:15:01));
    assert_eq!(
        said(&out, "cycle_left_out"),
        [(
            WEEK[1],
            json!({
                "entered": WEEK[0].to_string(), "legs": ["ce_short"],
                "last_mark_paise": paise, "last_mark_ts": marked
            })
        )]
    );
    let record = &left_out(&out, &document)[0];
    assert_eq!(
        (record.entered, record.trades.as_slice()),
        (WEEK[0], &[1][..])
    );
    assert_eq!(record.last_mark_paise, Some(paise));
    assert_eq!(record.last_mark_ts, Some(marked));
}

const EXPIRIES: [Date; 6] = [
    date!(2026 - 10 - 28),
    date!(2026 - 10 - 29),
    date!(2026 - 10 - 30),
    date!(2026 - 11 - 04),
    date!(2026 - 11 - 05),
    date!(2026 - 11 - 06),
];

fn one_book_unpriced(gone: Date) -> impl Fn(Date, Time) -> Priced {
    move |day, clock| Priced {
        spot: match clock >= time!(09:30) {
            true => SPOT + 2_000,
            false => SPOT,
        },
        call: (day != gone || clock < time!(10:00)).then_some(level(day) + 200),
        put: Some(level(day)),
        quoted: true,
    }
}

#[test]
fn one_leg_unpriced_while_the_others_are_held_on_leaves_the_whole_cycle_out() {
    let positional = json!({
        "type": "positional", "entry_dte": 6, "exit_dte": 4, "exit_at": "09:16:00"
    });
    let document = two_books(positional);
    for (gone, lost) in [(EXPIRIES[0], 0..3), (EXPIRIES[3], 3..6)] {
        let bench = bench_of(&EXPIRIES, one_book_unpriced(gone));
        let out = ran(&bench, &document, EXPIRIES[0], EXPIRIES[5]);
        let rows: Vec<Date> = out
            .days
            .iter()
            .filter(|day| day.is_lost())
            .map(|day| day.date)
            .collect();
        assert_eq!(rows, EXPIRIES[lost], "{gone}");
        let cycles = left_out(&out, &document);
        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].legs, ["ce_short", "pe_short"]);
        assert_eq!(cycles[0].trades.len(), 2);
        assert_ne!(agreed_total(&out, &document), 0, "{gone}");
    }
}

#[test]
fn a_same_day_re_entry_beside_a_spoiled_cycle_agrees_too() {
    let mut document = serde_json::to_value(two_books(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
    ))
    .unwrap();
    document["filters"]["excluded_dates"] = json!([WEEK[5].to_string()]);
    let document = crate::backtest::support::read_only(&document);
    for gone in &WEEK[..5] {
        let out = ran(
            &bench_of(&WEEK, one_book_unpriced(*gone)),
            &document,
            WEEK[0],
            WEEK[5],
        );
        assert_eq!(left_out(&out, &document).len(), 1, "{gone}");
        assert_ne!(agreed_total(&out, &document), 0, "{gone}");
        let known: Vec<Date> = known(&out.days).iter().map(|day| day.date).collect();
        let kept = match gone {
            first if *first == WEEK[0] => &WEEK[1..],
            last if *last == WEEK[4] => &WEEK[..5],
            _ => &WEEK[..],
        };
        assert_eq!(known, kept, "{gone}");
    }
}

#[test]
fn a_window_that_ends_inside_the_cycle_or_begins_after_its_entry_leaves_nothing_out() {
    let bench = bench_of(&WEEK, gone_on(WEEK[3]));
    let document = overnight_but(&[WEEK[3], WEEK[5]]);
    let before = ran(&bench, &document, WEEK[0], WEEK[2]);
    assert_eq!(left_out(&before, &document), []);
    assert_eq!(gross(&before)[2], None);
    assert_eq!(before.days[2].status, DayStatus::Traded);
    assert_eq!(said(&before, "holding_unclosed").len(), 1);
    let after = ran(&bench, &document, WEEK[3], WEEK[5]);
    assert_eq!(left_out(&after, &document), []);
    assert!(gross(&after).iter().all(Option::is_some));
    agreed_total(&after, &document);
}

#[test]
fn a_day_the_run_never_read_is_no_lost_day() {
    let bench = bench_of(&[WEEK[0], WEEK[1], WEEK[3], WEEK[4]], |_, _| QUIET);
    let out = ran(&bench, &overnight_but(&[WEEK[4]]), WEEK[0], WEEK[4]);
    let gap = out.days.iter().find(|day| day.date == WEEK[2]);
    if let Some(gap) = gap {
        assert_eq!(gap.status, DayStatus::NoData);
        assert!(!gap.is_lost());
    }
    for status in [DayStatus::NoData, DayStatus::AxisUntrusted] {
        let row = DailyRow::left_out(WEEK[2], status, Some(1));
        assert_eq!(row.data_source, None);
        assert!(!row.is_lost() && !row.lost().is_lost());
    }
    assert_eq!(left_out(&out, &overnight_but(&[WEEK[4]])), []);
}
