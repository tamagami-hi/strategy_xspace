use super::support::{document, ms};
use super::unpriced_support::*;
use crate::adjust::view::{Adjusted, Run, Stored, adjust_without};
use crate::backtest::days::Simulated;
use crate::backtest::input::{Extras, Progress, RunInput};
use crate::backtest::left_out::{counted_events, left_out_trades};
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::run::run_with;
use crate::backtest::support::{Bench, fields};
use crate::costs::brokerage::Plan;
use crate::costs::freeze::Freezes;
use crate::costs::support::plans;
use crate::market_table::rows::MarketRow;
use crate::metrics::report::UNVERIFIED_RATES;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::events::Event;
use crate::results::fills::FillReason;
use crate::results::json::read_json;
use crate::results::settings::{Settings, VixAt, VixFilter, VixOp};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::tables::{BrokeragePlanRow, ChargeRow};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use time::macros::{date, time};
use time::{Date, Duration};

const SAID: &str = "left out: an exit had no price";
const FRAME_VIX: i64 = 1_234;

fn overnight_but(excluded: &[Date]) -> Document {
    let excluded: Vec<String> = excluded.iter().map(Date::to_string).collect();
    overnight("09:20:00", "09:16:00", |doc| {
        doc["overall_risk"] = Value::Null;
        doc["filters"]["excluded_dates"] = json!(excluded);
    })
}

fn gone_on(gone: &[Date]) -> Bench {
    bench_of(&WEEK, |day, _| Priced {
        call: (!gone.contains(&day)).then_some(LTP),
        ..QUIET
    })
}

fn view_of(out: &Simulated, document: &Document, settings: &Settings) -> Adjusted {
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
    let gone = left_out_trades(&left_out(out, document));
    adjust_without(&stored, settings, &run, &gone)
}

fn said_in(labels: &[String]) -> Vec<&str> {
    let labels = labels.iter().map(String::as_str);
    labels.filter(|label| label.contains("left out")).collect()
}

#[test]
fn the_run_s_and_every_view_s_metrics_say_how_many_positions_were_left_out() {
    let document = overnight_but(&WEEK[5..]);
    for (gone, wanted) in [
        (&[][..], None),
        (&WEEK[2..3], Some(format!("1 position {SAID}"))),
        (&[WEEK[1], WEEK[4]], Some(format!("2 positions {SAID}"))),
    ] {
        let bench = gone_on(gone);
        let (_, summary) = bench.run(&document, fields(WEEK[0], WEEK[5]));
        let metrics = summary.unwrap().metrics;
        let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
        assert_eq!(said_in(&metrics.labels), wanted, "{gone:?}");
        assert!(metrics.net_pnl.value.is_some(), "{gone:?}");
        let out = ran(&bench, &document, WEEK[0], WEEK[5]);
        let slipped = Settings {
            slippage_pct_ppb: Some(5_000_000),
            ..Settings::default()
        };
        let view = view_of(&out, &document, &slipped);
        assert_eq!(said_in(&view.metrics.labels), wanted, "{gone:?}");
    }
}

const HOLDS: [Date; 6] = [
    date!(2026 - 10 - 28),
    date!(2026 - 10 - 29),
    date!(2026 - 10 - 30),
    date!(2026 - 11 - 04),
    date!(2026 - 11 - 05),
    date!(2026 - 11 - 06),
];

fn stopped_and_back(kind: Value, change: impl FnOnce(&mut Value)) -> Document {
    document(kind, |doc| {
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 25 });
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
        change(doc);
    })
}

#[test]
fn a_re_entry_of_the_same_holding_is_of_its_cycle_and_the_next_holding_is_another() {
    let bench = bench_of(&HOLDS, |day, clock| Priced {
        call: match (day == HOLDS[1], day == HOLDS[2]) {
            (true, _) if clock > time!(09:20:01) => None,
            (true, _) if clock == time!(09:20:01) => Some(12_600),
            (_, true) => Some(9_900),
            _ => Some(LTP),
        },
        ..QUIET
    });
    let kind = json!({
        "type": "positional", "entry_dte": 6, "exit_dte": 4, "exit_at": "15:00:00"
    });
    let document = stopped_and_back(kind, |doc| {
        doc["legs"][0]["risk"]["check_on"] = json!({ "type": "candle_close", "timeframe": "5m" });
    });
    let out = ran(&bench, &document, HOLDS[0], HOLDS[5]);
    let seen: Vec<(Date, FillReason, Option<i64>)> = out
        .trades
        .iter()
        .map(|trade| (trade.entry_date, trade.exit_reason, trade.gross_pnl))
        .collect();
    assert_eq!(
        seen,
        [
            (HOLDS[0], FillReason::StopLoss, None),
            (HOLDS[2], FillReason::TimeExit, Some(-20 * LOT)),
            (HOLDS[3], FillReason::TimeExit, Some(-20 * LOT)),
        ]
    );
    assert_eq!(out.trades[1].re_entry_count, 1);
    let cycles = left_out(&out, &document);
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].trades, [1, 2]);
    let lost: Vec<Date> = out
        .days
        .iter()
        .filter(|day| day.is_lost())
        .map(|day| day.date)
        .collect();
    assert_eq!(lost, HOLDS[..3]);
    assert_eq!(agreed_total(&out, &document), -20 * LOT);
}

fn table_before(first: Date) -> Vec<MarketRow> {
    (1..=30)
        .rev()
        .map(|back| {
            let spot = SPOT + back * 1_000 * if back % 2 == 0 { 1 } else { -1 };
            MarketRow {
                date: first - Duration::days(back),
                spot_open: Some(spot),
                spot_close: Some(spot + 500),
                vix_open: Some(1_000 + back * 10),
                vix_close: Some(1_000 + back * 10),
                realised_var_1s: Some(1e-4 + back as f64 * 1e-6),
                atm_iv_open: None,
                atm_iv_close: None,
            }
        })
        .collect()
}

#[test]
fn a_shared_day_keeps_the_vix_and_the_regimes_the_kept_cycle_entered_at() {
    let bench = bench_of(&WEEK[..3], |day, clock| Priced {
        call: match (day == WEEK[1], day == WEEK[2]) {
            (_, true) => None,
            (true, _) if clock == time!(09:16) || clock == time!(09:16:01) => Some(12_600),
            (true, _) if clock > time!(09:16:01) => Some(9_900),
            _ => Some(LTP),
        },
        ..QUIET
    });
    let kind = json!({ "type": "btst", "exit_next_day_at": "10:00:00" });
    let document = stopped_and_back(kind, |doc| {
        doc["timing"]["entry"] = json!({ "at": "15:00:00" });
        doc["filters"]["excluded_dates"] = json!([WEEK[2].to_string()]);
    });
    let rows = table_before(WEEK[0]);
    let extras = Extras {
        market_rows: &rows,
        ..Extras::default()
    };
    let range = fields(WEEK[0], WEEK[2]);
    let out = bench.simulate_with(&document, range, None, &extras);
    let shared = &out.days[1];
    assert_eq!((shared.status, shared.trades), (DayStatus::Traded, 2));
    assert_eq!(shared.first_entry_ts, Some(ms(WEEK[1], time!(09:20))));
    assert_eq!(kept_trades(&out, &document).len(), 2);
    assert_eq!(shared.vix_entry, Some(FRAME_VIX));
    let labels: BTreeSet<&str> = shared.regime_labels.keys().map(String::as_str).collect();
    assert!(labels.contains("vix_bucket"), "{labels:?}");
    let above = Settings {
        vix: Some(VixFilter {
            at: VixAt::Entry,
            op: VixOp::Above,
            value_x100: FRAME_VIX - 1,
            origin: None,
        }),
        ..Settings::default()
    };
    let view = view_of(&out, &document, &above);
    assert_eq!(view.days[1].removed_by, None);
    assert!(view.days[1].kept);
    let shown: Vec<u32> = view.trades.iter().map(|held| held.trade.trade_id).collect();
    assert_eq!(shown, [1, 2]);
}

fn brokered_from(first: Date) -> (RunRecord, Vec<Option<i64>>) {
    let bench = gone_on(&WEEK[1..2]);
    let rows: Vec<BrokeragePlanRow> = plans()
        .iter()
        .map(|row| BrokeragePlanRow {
            effective_from: first,
            ..row.clone()
        })
        .collect();
    let document = overnight_but(&WEEK[5..]);
    let range = fields(WEEK[0], WEEK[5]);
    let (catalogue, folder) = (bench.catalogue(&range), tempfile::tempdir().unwrap());
    let input = RunInput {
        brokerage: Some(Plan {
            name: "flat 20",
            rows: &rows,
            freezes: Freezes::NONE,
        }),
        ..bench.input(&document, range, &catalogue, folder.path())
    };
    let go = AtomicBool::new(false);
    let summary = run_with(&input, &Extras::default(), &mut |_: &Progress| {}, &go).unwrap();
    let record: RunRecord = read_json(&folder.path().join(RUN_FILE)).unwrap();
    assert_eq!(summary.unknown_charges, record.unknown_charges);
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let kept = days.iter().filter(|day| !day.is_lost());
    (record, kept.map(|day| day.charges).collect())
}

#[test]
fn a_plan_row_only_a_left_out_fill_lacks_is_no_unknown_charge_of_the_run() {
    let (record, charges) = brokered_from(WEEK[2]);
    assert!(charges.iter().all(Option::is_some), "{charges:?}");
    assert_eq!(record.unknown_charges, BTreeSet::new());
    let (record, charges) = brokered_from(WEEK[3]);
    assert_eq!(charges.iter().filter(|day| day.is_none()).count(), 1);
    let named: Vec<&str> = record.unknown_charges.iter().map(String::as_str).collect();
    assert_eq!(named, ["brokerage", "gst"]);
}

#[test]
fn a_rate_only_a_left_out_fill_read_unverified_puts_no_label_on_the_run() {
    let document = overnight_but(&WEEK[5..]);
    let labelled = |last: Date| {
        let mut bench = gone_on(&WEEK[1..2]);
        let later: Vec<_> = bench
            .charges
            .iter()
            .map(|charge| ChargeRow {
                id: charge.id + 10_000,
                effective_from: last.next_day().unwrap(),
                verified: true,
                ..charge.clone()
            })
            .collect();
        for charge in &mut bench.charges {
            charge.verified = false;
        }
        bench.charges.extend(later);
        let (_, summary) = bench.run(&document, fields(WEEK[0], WEEK[5]));
        let labels = summary.unwrap().metrics.labels;
        labels.iter().any(|label| label == UNVERIFIED_RATES)
    };
    assert!(!labelled(WEEK[1]));
    assert!(labelled(WEEK[2]));
}

#[test]
fn the_event_of_an_expiry_no_session_held_belongs_to_the_cycle_it_ended() {
    let days = [
        date!(2026 - 11 - 02),
        date!(2026 - 11 - 04),
        date!(2026 - 11 - 05),
    ];
    let bench = bench_of(&days, |_, _| QUIET);
    let document = overnight_but(&days[2..]);
    let out = ran(&bench, &document, days[0], days[2]);
    let kinds = |events: &[Event]| -> Vec<(Date, String)> {
        let codes = events
            .iter()
            .filter(|event| event.detail.contains("no_expiry_session"));
        codes
            .map(|event| (event.date, event.kind.clone()))
            .collect()
    };
    let missing = (days[1], "expiry_session_missing".to_string());
    assert_eq!(kinds(&out.events), [missing]);
    let counted = counted_events(out.events.clone(), &left_out(&out, &document));
    assert_eq!(kinds(&counted), []);
    let kept = |events: &[Event]| events.iter().filter(|event| event.date == days[2]).count();
    assert_eq!(kept(&counted), kept(&out.events));
}
