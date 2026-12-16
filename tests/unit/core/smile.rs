use super::*;
use crate::archive::chain::columns::Side;
use crate::market_table::rows::market_row;
use crate::smile::chain::{
    Frame, case_named, frames_of, open_day, rate_id, rates, reference, sessions,
};
use serde_json::Value;

const IV_TOLERANCE: f64 = 5e-5;
const SLOPE_TOLERANCE: f64 = 5e-5;
const PAISA_TOLERANCE: f64 = 1e-6;
const SIX_DAY_RECOVERY: f64 = 5e-5;
const EXPIRY_DAY_RECOVERY: f64 = 5e-3;
const SIX_DAY_BUTTERFLY: f64 = 5e-5;
const EXPIRY_DAY_BUTTERFLY: f64 = 2.5e-4;
const ABOVE_EVERY_BOUND: i64 = 10_000_000;

fn assert_near(found: Option<f64>, expected: &Value, tolerance: f64, what: &str) {
    let Some(value) = expected.as_f64() else {
        assert_eq!(found, None, "{what}");
        return;
    };
    let found = found.unwrap_or_else(|| panic!("{what} is unknown"));
    assert!(
        (found - value).abs() <= tolerance,
        "{what}: {found} against {value}"
    );
}

fn entry_ts(case: &Value) -> i64 {
    case["frames"][1]["timestamp_ms"].as_i64().unwrap()
}

fn rows_of(case: &Value, frames: &[Frame]) -> Vec<Row> {
    let (_root, day) = open_day(case, frames);
    day_rows(&day, Some(entry_ts(case)), &rates(), &sessions())
}

fn position(found: &Value) -> usize {
    found.as_u64().unwrap() as usize
}

#[test]
fn every_moment_matches_the_values_worked_from_the_quotes() {
    for case in reference() {
        let rows = rows_of(&case, &frames_of(&case));
        assert_eq!(rows.len(), 3, "{}", case["name"]);
        for (row, frame) in rows.iter().zip(case["frames"].as_array().unwrap()) {
            let expected = &frame["expected"];
            let what = |name: &str| format!("{} {} {name}", case["name"], frame["moment"]);
            assert_eq!(row.moment.name(), frame["moment"].as_str().unwrap());
            assert_eq!(row.ts, frame["timestamp_ms"].as_i64());
            assert_eq!(row.risk_free_rate_id, Some(rate_id()));
            let f = &expected["forward_paise"];
            assert_near(row.forward_paise, f, PAISA_TOLERANCE, &what("forward"));
            assert_near(row.years, &expected["years"], 1e-12, &what("years"));
            for (found, name) in [
                (row.iv_atm, "iv_atm"),
                (row.iv_call_25, "iv_call_25"),
                (row.iv_put_25, "iv_put_25"),
                (row.risk_reversal, "risk_reversal"),
                (row.butterfly, "butterfly"),
            ] {
                assert_near(found, &expected[name], IV_TOLERANCE, &what(name));
            }
            let slope = &expected["slope"];
            assert_near(row.slope, slope, SLOPE_TOLERANCE, &what("slope"));
            let strikes = expected["slope_strikes"].as_u64().map(|n| n as u32);
            assert_eq!(row.slope_strikes, strikes, "{}", what("slope_strikes"));
            let unknown = row.unknown.map(Reason::name);
            assert_eq!(unknown, expected["unknown"].as_str(), "{}", what("unknown"));
        }
    }
}

#[test]
fn the_wings_recover_the_smile_the_quotes_were_priced_from() {
    for (name, tolerance) in [
        ("six_days", SIX_DAY_RECOVERY),
        ("expiry_day", EXPIRY_DAY_RECOVERY),
    ] {
        let case = case_named(name);
        let rows = rows_of(&case, &frames_of(&case));
        assert_eq!(rows.len(), 3);
        for (row, frame) in rows.iter().zip(case["frames"].as_array().unwrap()) {
            if row.iv_call_25.is_some() {
                let true_iv = &frame["true_iv_call_25"];
                assert_near(row.iv_call_25, true_iv, tolerance, "the call wing");
            }
            let true_iv = &frame["true_iv_put_25"];
            assert_near(row.iv_put_25, true_iv, tolerance, "the put wing");
        }
    }
}

#[test]
fn a_day_with_no_entry_has_no_entry_row() {
    let case = case_named("six_days");
    let (_root, day) = open_day(&case, &frames_of(&case));
    let rows = day_rows(&day, None, &rates(), &sessions());
    let moments: Vec<Moment> = rows.iter().map(|row| row.moment).collect();
    assert_eq!(moments, [Moment::Open, Moment::Close]);
    assert!(rows.iter().all(|row| row.date == day.date()));
}

#[test]
fn the_butterfly_lands_on_the_smile_s_own_wherever_the_forward_falls_on_the_grid() {
    for (name, tolerance) in [
        ("six_days", SIX_DAY_BUTTERFLY),
        ("expiry_day", EXPIRY_DAY_BUTTERFLY),
    ] {
        let case = case_named(name);
        let rows = rows_of(&case, &frames_of(&case));
        let known = rows.iter().filter(|row| row.butterfly.is_some()).count();
        assert!(known >= 2, "{name}");
        for (row, frame) in rows.iter().zip(case["frames"].as_array().unwrap()) {
            if row.butterfly.is_some() {
                assert_near(row.butterfly, &frame["true_butterfly"], tolerance, name);
            }
        }
    }
}

#[test]
fn the_s_table_keeps_the_strike_nearest_the_spot_and_the_row_reads_at_the_forward() {
    for case in reference() {
        let (_root, day) = open_day(&case, &frames_of(&case));
        let rows = day_rows(&day, Some(entry_ts(&case)), &rates(), &sessions());
        let market = market_row(&day, None, &sessions(), &rates());
        let (open, close) = (&case["frames"][0], &case["frames"][2]);
        let table = |frame: &Value| frame["expected"]["s_table_iv_atm"].clone();
        assert_near(market.atm_iv_open, &table(open), IV_TOLERANCE, "open");
        assert_near(market.atm_iv_close, &table(close), IV_TOLERANCE, "close");
        assert_ne!(rows[0].iv_atm, market.atm_iv_open);
        assert_ne!(rows[2].iv_atm, market.atm_iv_close);
    }
}

#[test]
fn later_frames_change_neither_the_open_nor_the_entry_row() {
    for case in reference() {
        let frames = frames_of(&case);
        let whole = rows_of(&case, &frames);
        let cut = rows_of(&case, &frames[..2]);
        assert_eq!(whole[..2], cut[..2], "{}", case["name"]);
        assert_ne!(whole[2], cut[2], "{}", case["name"]);
    }
}

fn unquoted(frame: &Frame) -> Frame {
    let sides = [Side::Call, Side::Put];
    let positions = 0..frame.strikes.len();
    positions.fold(frame.clone(), |frame, position| {
        sides
            .iter()
            .fold(frame, |frame, side| frame.blanked(*side, position))
    })
}

#[test]
fn the_open_is_the_first_second_that_prices_the_smile() {
    let case = case_named("six_days");
    let frames = frames_of(&case);
    let opened = frames[0].timestamp_ms;
    let late = vec![
        unquoted(&frames[0]),
        unquoted(&frames[0]).at(opened + 1_000),
        frames[0].at(opened + 2_000),
    ];
    let rows = rows_of(&case, &[late, frames[1..].to_vec()].concat());
    let expected = rows_of(
        &case,
        &[vec![frames[0].at(opened + 2_000)], frames[1..].to_vec()].concat(),
    );
    assert_eq!(rows[0].ts, Some(opened as i64 + 2_000));
    assert!(rows[0].iv_atm.is_some());
    assert_eq!(rows, expected);
}

#[test]
fn an_open_never_priced_in_its_first_minutes_stays_at_the_first_second() {
    let case = case_named("six_days");
    let frames = frames_of(&case);
    let rows = rows_of(
        &case,
        &[vec![unquoted(&frames[0])], frames[1..].to_vec()].concat(),
    );
    assert_eq!(rows[0].ts, Some(frames[0].timestamp_ms as i64));
    assert_eq!(rows[0].iv_atm, None);
    assert_eq!(rows[0].unknown, Some(Reason::NoForward));
    assert!(rows[1].iv_atm.is_some());
}

#[test]
fn a_frame_at_the_sessions_close_is_not_the_close_row() {
    let case = case_named("six_days");
    let frames = frames_of(&case);
    let after = frames[2].at(frames[2].timestamp_ms + 1000);
    let extended = [frames.clone(), vec![after]].concat();
    let rows = rows_of(&case, &extended);
    assert_eq!(rows[2].ts, Some(frames[2].timestamp_ms as i64));
    assert_eq!(rows, rows_of(&case, &frames));
}

#[test]
fn an_out_of_bounds_strike_inside_the_range_adds_nothing_as_an_unknown_one() {
    let case = case_named("six_days");
    let frames = frames_of(&case);
    let frame = &frames[0];
    let expected = &case["frames"][0]["expected"];
    let at = position(&expected["call_bracket"][0]) - 2;
    let blank = rows_of(&case, &[frame.blanked(Side::Call, at)]);
    let wild = frame.quoted(Side::Call, at, ABOVE_EVERY_BOUND, ABOVE_EVERY_BOUND);
    let bounded = rows_of(&case, &[wild]);
    assert_eq!(bounded[0], blank[0]);
    let all = expected["slope_strikes"].as_u64().unwrap() as u32;
    assert_eq!(blank[0].slope_strikes, Some(all - 1));
}

#[test]
fn every_moment_and_reason_is_spelled_as_the_plan_spells_it() {
    let moments = [Moment::Open, Moment::Entry, Moment::Close].map(Moment::name);
    assert_eq!(moments, ["open", "entry", "close"]);
    let reasons = [
        (Reason::NoFrame, "no_frame"),
        (Reason::AxisUntrusted, "axis_untrusted"),
        (Reason::NoRate, "no_rate"),
        (Reason::Unclassified, "unclassified"),
        (Reason::NoSession, "no_session"),
        (Reason::Expired, "expired"),
        (Reason::NoForward, "no_forward"),
        (Reason::NoAtm, "no_atm"),
        (Reason::CallGap, "call_gap"),
        (Reason::PutGap, "put_gap"),
        (Reason::CallUnreached, "call_unreached"),
        (Reason::PutUnreached, "put_unreached"),
    ];
    for (reason, name) in reasons {
        assert_eq!(reason.name(), name);
    }
}
