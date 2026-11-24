use crate::margin::store::{Store, days, held, peak, read_day, read_days, reasons, spans};
use crate::margin::support::{ATM, LOT, MONTHLY, NEXT_WEEKLY};
use crate::results::trades::Trade;
use crate::span::name::Kind;
use crate::span::support::{BEGIN_OF_DAY, CONTRACT_ELM, DAY, call};
use time::macros::{date, time};
use time::{Date, Time};

const NEXT_DAY: Date = date!(2026 - 11 - 05);
const FRIDAY: Date = date!(2026 - 11 - 06);
const MONDAY: Date = date!(2026 - 11 - 09);
const SPAN: i64 = 15_600_000;
const WORSE: i64 = 16_250_000;
const ELM: i64 = 3_120_000;

fn worse() -> String {
    BEGIN_OF_DAY.replace("<a>-2100.00</a>", "<a>-2200.00</a>")
}

fn short(date: Date, at: Time, left: Option<(Date, Time)>) -> Vec<Trade> {
    let exit = left.map(|(date, time)| (date, time, 30_000));
    let entry = (date, at, 30_000);
    vec![held(1, call(MONTHLY, ATM), -LOT, entry, exit)]
}

fn second_file(store: &Store, created: &str, zipped: &str) {
    store.span_of(DAY, Kind::Intraday2, created, zipped, &worse());
}

#[test]
fn no_moment_reads_a_file_before_the_later_of_its_two_stamps() {
    for (created, zipped) in [
        ("202611041102", "2026-11-04T11:05"),
        ("202611041105", "2026-11-04T11:02"),
    ] {
        let store = Store::new();
        store.whole_day(DAY);
        second_file(&store, created, zipped);
        let trades = short(DAY, time!(09:20), Some((DAY, time!(11:05:59))));
        let day = read_day(&store, &trades, DAY);
        assert_eq!((day.span, day.m_t), (Some(SPAN), Some(SPAN + ELM)));
        assert_eq!(spans(&day), ["nsccl.20261104.i1"]);
        let trades = short(DAY, time!(11:05:59), Some((DAY, time!(11:06:01))));
        let day = read_day(&store, &trades, DAY);
        assert_eq!(day.span, Some(WORSE));
        assert_eq!(peak(&day, DAY), time!(11:06));
        assert_eq!(spans(&day), ["nsccl.20261104.i1", "nsccl.20261104.i2"]);
    }
}

#[test]
fn a_day_s_end_of_day_file_is_never_read_for_it() {
    let store = Store::new();
    store.whole_day(DAY);
    store.span_of(
        DAY,
        Kind::EndOfDay,
        "202611040900",
        "2026-11-04T09:01",
        &worse(),
    );
    let trades = short(DAY, time!(09:20), None);
    let day = read_day(&store, &trades, DAY);
    assert_eq!((day.span, day.m_t), (Some(SPAN), Some(SPAN + ELM)));
    assert_eq!(spans(&day), ["nsccl.20261104.i1"]);
    let store = Store::new();
    store.span(DAY, Kind::EndOfDay, "202611040900", "2026-11-04T09:01");
    store.contract_elm(DAY, CONTRACT_ELM);
    let day = read_day(&store, &trades, DAY);
    assert_eq!(
        reasons(&day),
        ["no_file: no SPAN file was in force for NIFTY"]
    );
}

#[test]
fn a_file_finished_after_the_close_values_only_what_is_held_past_it() {
    let store = Store::new();
    store.whole_day(DAY);
    store.span_of(
        DAY,
        Kind::Intraday5,
        "202611041532",
        "2026-11-04T15:43",
        &worse(),
    );
    let overnight = short(DAY, time!(15:00), None);
    let day = read_day(&store, &overnight, DAY);
    assert_eq!(day.m_t, Some(WORSE + ELM));
    assert_eq!(peak(&day, DAY), time!(15:44));
    let intraday = short(DAY, time!(15:00), Some((DAY, time!(15:40))));
    let day = read_day(&store, &intraday, DAY);
    assert_eq!(day.m_t, Some(SPAN + ELM));
    assert_eq!(spans(&day), ["nsccl.20261104.i1"]);
}

#[test]
fn a_day_missing_an_intra_day_file_keeps_the_one_before_it_and_shows_the_gap() {
    let store = Store::new();
    store.whole_day(DAY);
    store.span_of(
        DAY,
        Kind::Intraday3,
        "202611041231",
        "2026-11-04T12:33",
        &worse(),
    );
    let trades = short(DAY, time!(11:30), Some((DAY, time!(13:00))));
    let day = read_day(&store, &trades, DAY);
    assert_eq!(day.m_t, Some(WORSE + ELM));
    assert_eq!(peak(&day, DAY), time!(12:34));
    assert_eq!(spans(&day), ["nsccl.20261104.i1", "nsccl.20261104.i3"]);
}

fn late_begin_of_day(store: &Store) {
    store.span(DAY, Kind::BeginOfDay, "202611041000", "2026-11-04T10:00");
    store.contract_elm(DAY, CONTRACT_ELM);
}

#[test]
fn the_previous_session_s_end_of_day_file_stands_in_until_a_begin_of_day_file_that_came_late() {
    let store = Store::new();
    late_begin_of_day(&store);
    let tuesday = date!(2026 - 11 - 03);
    let (created, zipped) = ("202611031700", "2026-11-03T17:00");
    store.span_of(tuesday, Kind::EndOfDay, created, zipped, &worse());
    let early = short(DAY, time!(09:20), Some((DAY, time!(11:00))));
    let day = read_day(&store, &early, DAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(WORSE + ELM), true));
    assert_eq!(peak(&day, DAY), time!(09:20));
    assert_eq!(spans(&day), ["nsccl.20261103.s", "nsccl.20261104.i1"]);
    let before = short(DAY, time!(09:20), Some((DAY, time!(09:50))));
    let day = read_day(&store, &before, DAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(WORSE + ELM), true));
    assert_eq!(spans(&day), ["nsccl.20261103.s"]);
    let late = short(DAY, time!(10:01), Some((DAY, time!(11:00))));
    let day = read_day(&store, &late, DAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(SPAN + ELM), false));
    assert_eq!(spans(&day), ["nsccl.20261104.i1"]);
}

#[test]
fn a_position_carried_into_a_late_file_s_day_reads_the_stand_in_from_the_open() {
    let store = Store::new();
    late_begin_of_day(&store);
    let tuesday = date!(2026 - 11 - 03);
    let (created, zipped) = ("202611031700", "2026-11-03T17:00");
    store.span_of(tuesday, Kind::EndOfDay, created, zipped, &worse());
    let carried = short(tuesday, time!(15:00), Some((DAY, time!(12:00))));
    let day = read_day(&store, &carried, DAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(WORSE + ELM), true));
    assert_eq!(peak(&day, DAY), time!(09:15));
}

#[test]
fn a_stand_in_finished_after_a_moment_is_never_read_for_it() {
    let store = Store::new();
    late_begin_of_day(&store);
    let tuesday = date!(2026 - 11 - 03);
    let (created, zipped) = ("202611031700", "2026-11-04T09:30");
    store.span_of(tuesday, Kind::EndOfDay, created, zipped, &worse());
    let early = short(DAY, time!(09:20), Some((DAY, time!(09:50))));
    let day = read_day(&store, &early, DAY);
    assert_eq!(
        reasons(&day),
        ["no_file: no SPAN file was in force for NIFTY"]
    );
    let after = short(DAY, time!(09:31), Some((DAY, time!(09:50))));
    let day = read_day(&store, &after, DAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(WORSE + ELM), true));
}

#[test]
fn a_late_begin_of_day_file_that_is_refused_leaves_its_own_moments_unknown_and_no_earlier_one() {
    let store = Store::new();
    store.stored(DAY, Kind::BeginOfDay, "2026-11-04T10:00", "<spanFile>");
    store.contract_elm(DAY, CONTRACT_ELM);
    let tuesday = date!(2026 - 11 - 03);
    let (created, zipped) = ("202611031700", "2026-11-03T17:00");
    store.span_of(tuesday, Kind::EndOfDay, created, zipped, &worse());
    let before = short(DAY, time!(09:20), Some((DAY, time!(09:50))));
    let day = read_day(&store, &before, DAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(WORSE + ELM), true));
    let across = short(DAY, time!(09:20), Some((DAY, time!(11:00))));
    let day = read_day(&store, &across, DAY);
    assert_eq!(day.m_t, None);
    let found = reasons(&day);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("file_refused: nsccl.20261104.i1"),
        "{found:?}"
    );
}

#[test]
fn a_begin_of_day_file_that_came_late_with_no_previous_file_leaves_the_day_unknown_until_it() {
    let store = Store::new();
    late_begin_of_day(&store);
    let early = short(DAY, time!(09:20), Some((DAY, time!(11:00))));
    let day = read_day(&store, &early, DAY);
    assert_eq!(
        reasons(&day),
        ["no_file: no SPAN file was in force for NIFTY"]
    );
    assert_eq!((day.span, day.m_t, day.prior_eod), (None, None, false));
}

fn day_with_no_begin_of_day_file(store: &Store) {
    store.span(
        NEXT_DAY,
        Kind::Intraday2,
        "202611051102",
        "2026-11-05T11:05",
    );
    store.contract_elm(NEXT_DAY, CONTRACT_ELM);
}

#[test]
fn the_previous_session_s_end_of_day_file_stands_in_until_the_day_s_first_file() {
    let store = Store::new();
    store.span_of(
        DAY,
        Kind::EndOfDay,
        "202611041700",
        "2026-11-04T17:00",
        &worse(),
    );
    store.whole_day(DAY);
    day_with_no_begin_of_day_file(&store);
    let trades = short(NEXT_DAY, time!(09:20), Some((NEXT_DAY, time!(12:00))));
    let day = read_day(&store, &trades, NEXT_DAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(WORSE + ELM), true));
    assert_eq!(peak(&day, NEXT_DAY), time!(09:20));
    assert_eq!(spans(&day), ["nsccl.20261104.s", "nsccl.20261105.i2"]);
    let late = short(NEXT_DAY, time!(11:06), Some((NEXT_DAY, time!(12:00))));
    let day = read_day(&store, &late, NEXT_DAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(SPAN + ELM), false));
    assert_eq!(spans(&day), ["nsccl.20261105.i2"]);
}

#[test]
fn friday_s_end_of_day_file_stands_in_on_monday_and_no_older_one_ever_does() {
    let store = Store::new();
    store.span(FRIDAY, Kind::EndOfDay, "202611061700", "2026-11-06T17:00");
    store.contract_elm(MONDAY, CONTRACT_ELM);
    let trades = short(MONDAY, time!(09:20), Some((MONDAY, time!(12:00))));
    let day = read_day(&store, &trades, MONDAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(SPAN + ELM), true));
    let store = Store::new();
    store.span(NEXT_DAY, Kind::EndOfDay, "202611051700", "2026-11-05T17:00");
    store.contract_elm(MONDAY, CONTRACT_ELM);
    let day = read_day(&store, &trades, MONDAY);
    assert_eq!(
        reasons(&day),
        ["no_file: no SPAN file was in force for NIFTY"]
    );
    let store = Store::new();
    store.whole_day(FRIDAY);
    store.contract_elm(MONDAY, CONTRACT_ELM);
    let day = read_day(&store, &trades, MONDAY);
    assert_eq!(
        reasons(&day),
        ["no_file: no SPAN file was in force for NIFTY"]
    );
}

#[test]
fn no_day_s_file_stands_in_for_another_day_that_has_its_own() {
    let store = Store::new();
    store.span_of(
        DAY,
        Kind::EndOfDay,
        "202611041700",
        "2026-11-04T17:00",
        &worse(),
    );
    store.whole_day(DAY);
    store.whole_day(NEXT_DAY);
    let trades = short(DAY, time!(15:00), Some((NEXT_DAY, time!(12:00))));
    let read = read_days(&store, &trades, &days(&[DAY, NEXT_DAY]));
    for (day, file) in read.iter().zip(["nsccl.20261104.i1", "nsccl.20261105.i1"]) {
        assert_eq!((day.m_t, day.prior_eod), (Some(SPAN + ELM), false));
        assert_eq!(spans(day), [file]);
    }
}

#[test]
fn a_stand_in_whose_rest_tier_expires_today_is_split_by_today_and_crosses_no_spread() {
    let tuesday = date!(2026 - 11 - 10);
    let one = "<tier><tn>1</tn><sPe>20261109</sPe><ePe>20261229</ePe></tier></scanTiers>";
    let two = "<tier><tn>1</tn><sPe>20261109</sPe><ePe>20261109</ePe></tier>\
        <tier><tn>2</tn><sPe>20261110</sPe><ePe>20261229</ePe></tier></scanTiers>";
    let of_today = BEGIN_OF_DAY.replace("20261117", "20261110");
    assert!(of_today.contains(one));
    let no_expired_spread: String = of_today
        .lines()
        .filter(|line| !(line.starts_with("<dSpread>") && line.contains("<pe>20261109</pe>")))
        .map(|line| format!("{line}\n"))
        .collect();
    assert!(no_expired_spread.contains("<pe>20261110</pe><rs>A</rs>"));
    let text = no_expired_spread.replacen(one, two, 1);
    let store = Store::new();
    let (created, zipped) = ("202611091700", "2026-11-09T17:00");
    store.span_of(MONDAY, Kind::EndOfDay, created, zipped, &text);
    let rates = CONTRACT_ELM.replace("17-NOV-2026", "10-NOV-2026");
    store.contract_elm(tuesday, &rates);
    let exit = Some((tuesday, time!(12:00), 20_000));
    let entry = (tuesday, time!(09:20), 20_000);
    let trades = [
        held(1, call(tuesday, ATM), -LOT, entry, exit),
        held(2, call(MONTHLY, ATM), LOT, entry, exit),
    ];
    let day = read_day(&store, &trades, tuesday);
    let (short_s_worst, long_s_worst) = (214_000, 29_900);
    let scan = 65 * (short_s_worst + long_s_worst);
    let option_value = 65 * (30_000 - 26_000);
    assert_eq!(scan - option_value, 15_593_500);
    assert_eq!((day.span, day.prior_eod), (Some(15_593_500), true));
    assert_eq!(day.elm, Some(65 * 2_400_000 / 50));
    assert_eq!(day.m_t, Some(15_593_500 + 3_120_000));
    assert_eq!(spans(&day), ["nsccl.20261109.s"]);
}

#[test]
fn an_expiry_day_valued_on_the_evening_before_still_splits_the_expiring_contracts() {
    let store = Store::new();
    store.span(FRIDAY, Kind::EndOfDay, "202611061700", "2026-11-06T17:00");
    store.contract_elm(MONDAY, CONTRACT_ELM);
    let exit = Some((MONDAY, time!(12:00), 20_000));
    let entry = (MONDAY, time!(09:20), 20_000);
    let trades = [
        held(1, call(MONDAY, ATM), -LOT, entry, exit),
        held(2, call(NEXT_WEEKLY, ATM), LOT, entry, exit),
    ];
    let day = read_day(&store, &trades, MONDAY);
    assert_eq!((day.span, day.prior_eod), (Some(15_600_000), true));
}
