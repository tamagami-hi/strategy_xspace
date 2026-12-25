use super::support::{document, ms};
use super::unpriced_support::*;
use crate::adjust::filters::removed_by;
use crate::backtest::days::Simulated;
use crate::backtest::input::Extras;
use crate::backtest::support::fields;
use crate::market_table::rows::MarketRow;
use crate::results::daily::DailyRow;
use crate::results::fills::FillReason;
use crate::results::settings::{Settings, VixAt, VixFilter, VixOp};
use serde_json::json;
use std::collections::BTreeMap;
use time::macros::time;
use time::{Date, Duration, Time};

const BACK: i64 = 1_500;
const AGAIN: i64 = 1_900;

fn stopped_and_back_in_the_morning(day: Date, clock: Time, last: Option<i64>) -> Priced {
    let morning = day == DAYS[1];
    Priced {
        call: match morning {
            true if clock == time!(09:16) || clock == time!(09:16:01) => Some(12_600),
            true if clock >= time!(15:00) => last,
            true if clock > time!(09:16:01) => Some(9_900),
            _ => Some(LTP),
        },
        vix: match morning {
            true if clock == time!(09:20) => BACK,
            true if clock == time!(15:00) => AGAIN,
            _ => QUIET.vix,
        },
        ..QUIET
    }
}

fn closes_before(first: Date) -> Vec<MarketRow> {
    let days = (1..=30).rev();
    days.map(|back| MarketRow {
        date: first - Duration::days(back),
        spot_open: Some(SPOT),
        spot_close: Some(SPOT),
        vix_open: Some(1_000 + back * 30),
        vix_close: Some(1_000 + back * 30),
        realised_var_1s: None,
        atm_iv_open: None,
        atm_iv_close: None,
    })
    .collect()
}

fn walked(last: Option<i64>) -> Simulated {
    let bench = bench_of(&DAYS[..3], |day, clock| {
        stopped_and_back_in_the_morning(day, clock, last)
    });
    let kind = json!({ "type": "btst", "exit_next_day_at": "10:00:00" });
    let document = document(kind, |doc| {
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 25 });
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
        doc["timing"]["entry"] = json!({ "at": "15:00:00" });
    });
    let rows = closes_before(DAYS[0]);
    let extras = Extras {
        market_rows: &rows,
        ..Extras::default()
    };
    bench.simulate_with(&document, fields(DAYS[0], DAYS[2]), None, &extras)
}

fn entries_on(out: &Simulated, date: Date) -> Vec<(i64, FillReason)> {
    let opened = out
        .fills
        .iter()
        .filter(|fill| fill.opens && fill.date == date);
    opened.map(|fill| (fill.decision_ts, fill.reason)).collect()
}

fn at_entry(op: VixOp, value_x100: i64) -> Settings {
    let filter = VixFilter {
        at: VixAt::Entry,
        op,
        value_x100,
        origin: None,
    };
    Settings {
        vix: Some(filter),
        ..Settings::default()
    }
}

fn reads_its_first_entry(day: &DailyRow) {
    assert_eq!(day.first_entry_ts, Some(ms(DAYS[1], time!(09:20))));
    assert_eq!(day.vix_entry, Some(BACK));
    assert_eq!(removed_by(&at_entry(VixOp::Above, BACK - 1), day), None);
    assert_eq!(removed_by(&at_entry(VixOp::Below, BACK + 1), day), None);
    assert_eq!(removed_by(&at_entry(VixOp::Above, BACK), day), Some("vix"));
    let bucket = day.regime_labels.get("vix_bucket").map(String::as_str);
    assert_eq!(bucket, Some("mid"));
    let mid = Settings {
        regimes: Some(BTreeMap::from([(
            "vix_bucket".to_string(),
            vec!["mid".to_string()],
        )])),
        ..Settings::default()
    };
    assert_eq!(removed_by(&mid, day), None);
}

#[test]
fn a_holding_back_in_on_its_exit_morning_keeps_the_vix_it_entered_at_when_no_other_follows() {
    let out = walked(None);
    let again = (ms(DAYS[1], time!(09:20)), FillReason::ReEntry);
    assert_eq!(entries_on(&out, DAYS[1]), [again]);
    reads_its_first_entry(&out.days[1]);
}

#[test]
fn a_position_entered_after_it_that_day_leaves_the_day_the_vix_of_its_first_entry() {
    let out = walked(Some(LTP));
    let again = (ms(DAYS[1], time!(09:20)), FillReason::ReEntry);
    let next = (ms(DAYS[1], time!(15:00)), FillReason::Entry);
    assert_eq!(entries_on(&out, DAYS[1]), [again, next]);
    reads_its_first_entry(&out.days[1]);
    let of_trades: Vec<Option<i64>> = out.trades.iter().map(|trade| trade.vix_entry).collect();
    assert_eq!(of_trades[..3], [Some(QUIET.vix), Some(BACK), Some(AGAIN)]);
}

#[test]
fn an_exit_day_with_no_entry_before_the_exit_reads_as_it_did() {
    let kind = json!({ "type": "btst", "exit_next_day_at": "10:00:00" });
    let document = document(kind, |doc| {
        doc["timing"]["entry"] = json!({ "at": "15:00:00" });
    });
    let bench = bench_of(&DAYS[..3], |_, clock| Priced {
        vix: match clock == time!(15:00) {
            true => AGAIN,
            false => QUIET.vix,
        },
        ..QUIET
    });
    let out = ran(&bench, &document, DAYS[0], DAYS[2]);
    let entered = Some(ms(DAYS[1], time!(15:00)));
    let read = (out.days[1].first_entry_ts, out.days[1].vix_entry);
    assert_eq!(read, (entered, Some(AGAIN)));
}

#[test]
fn a_position_after_one_left_out_that_day_gives_the_day_its_own_entry() {
    let kind = json!({ "type": "btst", "exit_next_day_at": "10:00:00" });
    let document = document(kind, |doc| {
        let mut put = doc["legs"][0].clone();
        put["id"] = json!("pe_short");
        put["instrument"]["side"] = json!("PE");
        put["strike"]["strike_paise"] = json!(PUT);
        put["risk"]["stop_loss"] = json!({ "type": "pct", "value": 25 });
        put["reentry"] = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "underlying", "value_paise": 5_000 });
        doc["legs"].as_array_mut().unwrap().push(put);
        doc["timing"]["entry"] = json!({ "at": "15:00:00" });
    });
    let bench = bench_of(&DAYS[..3], |day, clock| {
        let gone = day == DAYS[0] && clock >= time!(15:15);
        let morning = stopped_and_back_in_the_morning(day, clock, Some(LTP));
        Priced {
            spot: if gone { SPOT + 10_000 } else { SPOT },
            call: (!gone).then_some(LTP),
            put: morning.call,
            ..morning
        }
    });
    let out = ran(&bench, &document, DAYS[0], DAYS[2]);
    assert_eq!(left_out(&out, &document).len(), 1);
    let again = (ms(DAYS[1], time!(09:20)), FillReason::ReEntry);
    assert_eq!(entries_on(&out, DAYS[1])[0], again);
    let own = Some(ms(DAYS[1], time!(15:00)));
    let read = (out.days[1].first_entry_ts, out.days[1].vix_entry);
    assert_eq!(read, (own, Some(AGAIN)));
}
