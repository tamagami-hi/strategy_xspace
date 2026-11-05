use super::*;
use crate::archive::chain::columns::Side;
use crate::archive::support::{day_identity, days};
use crate::smile::chain::{
    Frame, QUOTES, case_named, frames_of, open_day, open_named, rates, sessions,
};
use serde_json::Value;
use std::sync::Arc;

const SECOND_MS: u64 = 1000;
const MINUTE_MS: u64 = 60_000;

fn six_days() -> (Value, Frame) {
    let case = case_named("six_days");
    let frame = frames_of(&case).remove(0);
    (case, frame)
}

fn bracket(case: &Value, name: &str, at: usize) -> usize {
    case["frames"][0]["expected"][name][at].as_u64().unwrap() as usize
}

fn read(case: &Value, frame: &Frame) -> Row {
    let (_root, day) = open_day(case, std::slice::from_ref(frame));
    day_rows(&day, None, &rates(), &sessions())[0]
}

fn assert_measures_unknown(row: &Row) {
    assert_eq!(row.risk_reversal, None);
    assert_eq!(row.butterfly, None);
    assert_eq!(row.slope, None);
    assert_eq!(row.slope_strikes, None);
}

fn assert_unread(row: &Row, reason: Reason) {
    assert_eq!(row.unknown, Some(reason), "{:?}", row.moment);
    assert_eq!(row.forward_paise, None);
    assert_eq!(row.years, None);
    assert_eq!(row.risk_free_rate_id, None);
    assert_eq!(row.iv_atm, None);
    assert_eq!(row.iv_call_25, None);
    assert_eq!(row.iv_put_25, None);
    assert_measures_unknown(row);
}

#[test]
fn an_unknown_strike_beside_a_wing_leaves_that_wing_unknown() {
    let (case, frame) = six_days();
    for (side, name, reason) in [
        (Side::Call, "call_bracket", Reason::CallGap),
        (Side::Put, "put_bracket", Reason::PutGap),
    ] {
        for end in 0..2 {
            let row = read(&case, &frame.blanked(side, bracket(&case, name, end)));
            assert_eq!(row.unknown, Some(reason), "{name} {end}");
            assert_measures_unknown(&row);
            assert!(row.iv_atm.is_some());
            let (lost, kept) = match side {
                Side::Call => (row.iv_call_25, row.iv_put_25),
                Side::Put => (row.iv_put_25, row.iv_call_25),
            };
            assert_eq!(lost, None, "{name} {end}");
            assert!(kept.is_some(), "{name} {end}");
        }
    }
}

#[test]
fn a_wing_the_axis_stops_short_of_is_unreached() {
    let (case, frame) = six_days();
    let width = frame.strikes.len();
    let short_call = frame.cut(0..bracket(&case, "call_bracket", 0) + 1);
    let row = read(&case, &short_call);
    assert_eq!(row.unknown, Some(Reason::CallUnreached));
    assert_eq!(row.iv_call_25, None);
    assert!(row.iv_put_25.is_some());
    assert_measures_unknown(&row);
    let short_put = frame.cut(bracket(&case, "put_bracket", 0)..width);
    let row = read(&case, &short_put);
    assert_eq!(row.unknown, Some(Reason::PutUnreached));
    assert_eq!(row.iv_put_25, None);
    assert!(row.iv_call_25.is_some());
    assert_measures_unknown(&row);
}

#[test]
fn a_first_strike_already_under_the_wing_is_unreached_and_borrows_nothing() {
    let case = case_named("expiry_day");
    let frames = frames_of(&case);
    let (_root, day) = open_day(&case, &frames);
    let close = day_rows(&day, None, &rates(), &sessions())[1];
    assert_eq!(close.unknown, Some(Reason::CallUnreached));
    assert_eq!(close.iv_call_25, None);
    assert!(close.iv_put_25.is_some());
    assert!(close.iv_atm.is_some());
}

#[test]
fn an_unknown_neighbour_of_the_forward_leaves_the_risk_reversal_and_nothing_that_needs_it() {
    let (case, frame) = six_days();
    let below = bracket(&case, "atm_neighbours", 0);
    let above = bracket(&case, "atm_neighbours", 1);
    for blank in [
        frame.blanked(Side::Put, below),
        frame.blanked(Side::Call, above),
    ] {
        let row = read(&case, &blank);
        assert_eq!(row.unknown, Some(Reason::NoAtm));
        assert_eq!(row.iv_atm, None);
        assert_eq!(row.butterfly, None);
        assert_eq!(row.slope, None);
        assert_eq!(row.slope_strikes, None);
        let (call, put) = (row.iv_call_25.unwrap(), row.iv_put_25.unwrap());
        assert_eq!(row.risk_reversal, Some(call - put));
    }
}

#[test]
fn the_in_the_money_quote_at_a_neighbour_of_the_forward_is_not_read() {
    let (case, frame) = six_days();
    let below = bracket(&case, "atm_neighbours", 0);
    let above = bracket(&case, "atm_neighbours", 1);
    let whole = read(&case, &frame);
    let row = read(
        &case,
        &frame.blanked(Side::Call, below).blanked(Side::Put, above),
    );
    assert_eq!(row.unknown, None);
    let (found, kept) = (row.iv_atm.unwrap(), whole.iv_atm.unwrap());
    assert!((found - kept).abs() < 1e-3, "{found} against {kept}");
}

#[test]
fn a_forward_beyond_the_axis_has_no_neighbour_above_it() {
    let (case, frame) = six_days();
    let below = bracket(&case, "atm_neighbours", 0);
    let row = read(&case, &frame.cut(0..below + 1));
    assert_eq!(row.unknown, Some(Reason::NoAtm));
    assert_eq!(row.iv_atm, None);
    assert_eq!(row.iv_call_25, None);
}

#[test]
fn the_atm_is_named_before_a_wing_and_the_call_before_the_put() {
    let (case, frame) = six_days();
    let call = bracket(&case, "call_bracket", 0);
    let put = bracket(&case, "put_bracket", 0);
    let no_wings = frame.blanked(Side::Call, call).blanked(Side::Put, put);
    assert_eq!(read(&case, &no_wings).unknown, Some(Reason::CallGap));
    let below = bracket(&case, "atm_neighbours", 0);
    let no_atm = no_wings.blanked(Side::Put, below);
    assert_eq!(read(&case, &no_atm).unknown, Some(Reason::NoAtm));
}

#[test]
fn an_entry_second_the_chain_did_not_capture_reads_no_frame_and_not_the_frame_before() {
    let case = case_named("six_days");
    let frames = frames_of(&case);
    let (_root, day) = open_day(&case, &frames);
    let captured = frames[1].timestamp_ms as i64;
    for second in [captured + SECOND_MS as i64, -1000] {
        let rows = day_rows(&day, Some(second), &rates(), &sessions());
        assert_eq!(rows[1].moment, Moment::Entry);
        assert_eq!(rows[1].ts, None);
        assert_unread(&rows[1], Reason::NoFrame);
        assert!(rows[0].iv_atm.is_some());
        assert!(rows[2].iv_atm.is_some());
    }
}

#[test]
fn a_session_with_no_frame_inside_it_reads_no_frame() {
    let case = case_named("six_days");
    let frames = frames_of(&case);
    let early = frames[0].at(frames[0].timestamp_ms - MINUTE_MS);
    let (_root, day) = open_day(&case, &[early]);
    let rows = day_rows(&day, None, &rates(), &sessions());
    assert_eq!(rows.len(), 2);
    for row in &rows {
        assert_eq!(row.ts, None);
        assert_unread(row, Reason::NoFrame);
    }
}

#[test]
fn a_schema_1_day_reads_axis_untrusted_in_every_row() {
    let written = days()
        .iter()
        .find(|day| day["axis_untrusted"] == true && day["root"] == "archive")
        .unwrap();
    let (root, underlying, date) = day_identity(written);
    let day = DayColumns::open(&root, underlying, date, &QUOTES).unwrap();
    let day = Arc::new(day);
    let captured = day.timestamp_ms(0) as i64;
    for entry in [captured, captured - SECOND_MS as i64] {
        let rows = day_rows(&day, Some(entry), &rates(), &sessions());
        assert_eq!(rows.len(), 3);
        rows.iter()
            .for_each(|row| assert_unread(row, Reason::AxisUntrusted));
    }
}

#[test]
fn no_rate_in_force_reads_no_rate_with_its_frame_named() {
    let (case, frame) = six_days();
    let (_root, day) = open_day(&case, std::slice::from_ref(&frame));
    let rows = day_rows(&day, None, &[], &sessions());
    assert_eq!(rows.len(), 2);
    for row in &rows {
        assert_eq!(row.ts, Some(frame.timestamp_ms as i64));
        assert_unread(row, Reason::NoRate);
    }
}

#[test]
fn no_session_in_force_reads_no_session_and_an_entry_keeps_its_frame() {
    let (case, frame) = six_days();
    let (_root, day) = open_day(&case, std::slice::from_ref(&frame));
    let entry = frame.timestamp_ms as i64;
    let rows = day_rows(&day, Some(entry), &rates(), &[]);
    assert_eq!(rows[0].ts, None);
    assert_eq!(rows[1].ts, Some(entry));
    assert_eq!(rows[2].ts, None);
    rows.iter()
        .for_each(|row| assert_unread(row, Reason::NoSession));
}

#[test]
fn an_index_no_exchange_is_classified_for_reads_unclassified() {
    let (case, frame) = six_days();
    let (_root, day) = open_named("ZZZ", &case, std::slice::from_ref(&frame));
    let rows = day_rows(&day, Some(frame.timestamp_ms as i64), &rates(), &sessions());
    assert_eq!(rows.len(), 3);
    rows.iter()
        .for_each(|row| assert_unread(row, Reason::Unclassified));
}

#[test]
fn a_frame_at_or_after_the_expiry_instant_reads_expired() {
    let case = case_named("expiry_day");
    let frame = frames_of(&case).remove(0);
    let late = 6 * 60 * MINUTE_MS + 16 * MINUTE_MS;
    let after = frame.at(frame.timestamp_ms + late);
    let (_root, day) = open_day(&case, std::slice::from_ref(&after));
    let rows = day_rows(&day, Some(after.timestamp_ms as i64), &rates(), &sessions());
    assert_unread(&rows[0], Reason::NoFrame);
    assert_eq!(rows[1].ts, Some(after.timestamp_ms as i64));
    assert_unread(&rows[1], Reason::Expired);
}

#[test]
fn a_frame_with_no_two_sided_strike_reads_no_forward() {
    let (case, frame) = six_days();
    let blank =
        (0..frame.strikes.len()).fold(frame.clone(), |frame, at| frame.blanked(Side::Call, at));
    assert_unread(&read(&case, &blank), Reason::NoForward);
}
