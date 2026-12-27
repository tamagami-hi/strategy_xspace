use super::*;
use crate::live::hours::tests::{MONDAY, monday};
use time::macros::datetime;

const NOON: OffsetDateTime = datetime!(2026-12-28 12:00 +05:30);
const EARLY: OffsetDateTime = datetime!(2026-12-28 08:40 +05:30);

fn facts(now: OffsetDateTime, line: Line, file: Option<OffsetDateTime>) -> Facts {
    Facts {
        now,
        today: Today::Session(monday()),
        has_a_source: true,
        line,
        file,
        before: Standing::UNKNOWN,
    }
}

fn said(standing: Standing) -> (&'static str, Option<&'static str>, Option<&'static str>) {
    let waiting = standing.waiting_for.map(For::name);
    (standing.state.name(), waiting, standing.reason)
}

#[test]
fn without_a_setting_and_without_the_folder_live_is_off_whatever_the_day() {
    let facts = Facts {
        has_a_source: false,
        ..facts(NOON, Line::NotSetUp, Some(NOON))
    };
    assert_eq!(said(facts.standing()), ("off", None, Some("not_set_up")));
}

#[test]
fn a_day_without_a_session_and_one_whose_hours_are_not_known_say_so() {
    let on = |today| Facts {
        today,
        ..facts(NOON, Line::NotSetUp, Some(NOON))
    };
    let none = on(Today::NoSession(MONDAY)).standing();
    assert_eq!(said(none), ("no_session", None, Some("no_session")));
    let unknown = on(Today::HoursUnknown(MONDAY)).standing();
    assert_eq!(said(unknown), ("no_session", None, Some("hours_unknown")));
}

#[test]
fn the_file_alone_carries_the_day_and_says_why_the_line_does_not() {
    let written = NOON - Duration::seconds(2);
    let standing = facts(NOON, Line::NotSetUp, Some(written)).standing();
    assert_eq!(said(standing), ("live", None, Some("not_set_up")));
    let price = LastPrice {
        at: written,
        from: From::File,
    };
    assert_eq!(standing.last_price, Some(price));
    assert_eq!(standing.since, Some(NOON));
    let refused = Line::Stopped {
        reason: "unauthorized",
    };
    let standing = facts(NOON, refused, Some(written)).standing();
    assert_eq!(said(standing), ("live", None, Some("unauthorized")));
}

#[test]
fn a_price_of_the_line_goes_before_the_file_and_needs_no_reason() {
    let line = Line::Delivers { last: NOON };
    let standing = facts(NOON, line, Some(NOON)).standing();
    assert_eq!(said(standing), ("live", None, None));
    assert_eq!(standing.last_price.unwrap().from, From::Line);
}

#[test]
fn live_since_stays_the_moment_it_began() {
    let before = facts(NOON, Line::NotSetUp, Some(NOON)).standing();
    let later = NOON + Duration::minutes(5);
    let after = Facts {
        before,
        ..facts(later, Line::NotSetUp, Some(later))
    };
    assert_eq!(after.standing().since, Some(NOON));
}

#[test]
fn before_the_first_price_it_says_what_it_waits_for_and_until_when() {
    let hours = monday();
    let line = Line::Waiting {
        what: For::Token,
        expected: Some(hours.token_from()),
        reason: None,
    };
    let standing = facts(EARLY, line, None).standing();
    assert_eq!(said(standing), ("waiting", Some("token"), None));
    assert_eq!(standing.expected, Some(hours.token_from()));
    let written = hours.open - Duration::seconds(3);
    let open = facts(written, Line::NotSetUp, Some(written)).standing();
    assert_eq!(said(open), ("waiting", Some("open"), Some("not_set_up")));
    assert_eq!(open.expected, Some(hours.open));
}

#[test]
fn a_file_that_stands_still_carries_nothing_and_the_last_price_stays_told() {
    let written = NOON - Duration::seconds(30);
    let standing = facts(NOON, Line::NotSetUp, Some(written)).standing();
    assert_eq!(standing.state, State::Live);
    let later = NOON + Duration::seconds(1);
    let stopped = Facts {
        before: standing,
        ..facts(later, Line::NotSetUp, Some(written))
    };
    let stopped = stopped.standing();
    assert_eq!(said(stopped), ("stopped", None, Some("no_file")));
    assert_eq!(stopped.last_price, standing.last_price);
    let lost = Line::Waiting {
        what: For::Line,
        expected: None,
        reason: Some("line_lost"),
    };
    let waits = facts(NOON, lost, None).standing();
    assert_eq!(said(waits), ("waiting", Some("line"), Some("line_lost")));
}

#[test]
fn at_the_close_it_is_closed_and_keeps_the_last_price() {
    let close = monday().close;
    let last = close - Duration::seconds(1);
    let before = facts(last, Line::NotSetUp, Some(last)).standing();
    assert_eq!(before.state, State::Live);
    let after = Facts {
        before,
        ..facts(close, Line::NotSetUp, Some(close))
    };
    let after = after.standing();
    assert_eq!(said(after), ("closed", None, None));
    assert_eq!(after.last_price, before.last_price);
}

#[test]
fn a_line_whose_last_price_is_old_gives_way_to_the_file_and_is_called_lost() {
    let old = Line::Delivers {
        last: NOON - Duration::seconds(31),
    };
    let from_the_file = facts(NOON, old, Some(NOON)).standing();
    assert_eq!(said(from_the_file), ("live", None, Some("line_lost")));
    assert_eq!(from_the_file.last_price.unwrap().from, From::File);
    let neither = facts(NOON, old, None).standing();
    assert_eq!(said(neither), ("stopped", None, Some("line_lost")));
    let fresh = Line::Delivers {
        last: NOON - Duration::seconds(30),
    };
    assert_eq!(
        said(facts(NOON, fresh, None).standing()),
        ("live", None, None)
    );
}

#[test]
fn everybody_reads_where_the_prices_come_from_and_not_what_the_token_service_said() {
    let shown = [
        "not_set_up",
        "no_file",
        "line_lost",
        "line_refused",
        "line_late",
        "no_list",
    ];
    for reason in shown.into_iter().chain(["no_session", "hours_unknown"]) {
        assert_eq!(for_everybody(reason), reason);
    }
    for reason in ["locked", "unauthorized", "no_token_yet", "another_account"] {
        assert_eq!(for_everybody(reason), "line_lost");
    }
}
