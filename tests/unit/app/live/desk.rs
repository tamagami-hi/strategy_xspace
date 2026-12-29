use super::*;
use crate::live::hours::tests::{MONDAY, monday};
use crate::live::standing::{For, LastPrice};
use ssp_core::whatif::played::Closes;
use time::Duration;

fn off() -> LiveSetup {
    LiveSetup::Off {
        missing: vec!["SSP_LIVE_TOKEN_URL"],
        unusable: vec![Unusable {
            name: "SSP_LIVE_TOKEN_TOTP_SEED",
            why: "it is not base32",
        }],
    }
}

fn named(name: &str) -> Underlying {
    Underlying::from_name(name).unwrap()
}

fn standing(state: State) -> Standing {
    Standing {
        state,
        ..Standing::UNKNOWN
    }
}

fn open_desk() -> Live {
    let live = Live::of(&off(), None);
    live.begin(Today::Session(monday()));
    live.stand(standing(State::Live));
    live
}

#[test]
fn every_field_of_the_contract_is_there_before_anything_is_known() {
    let now = monday().open;
    let view = Live::of(&off(), None).view(Reader::Admin, now);
    let expected = json!({
        "now_ts": millis(now),
        "date": "2026-12-28",
        "state": "waiting",
        "opens_ts": null,
        "closes_ts": null,
        "missing_settings": ["SSP_LIVE_TOKEN_URL"],
        "unusable_settings": [{"name": "SSP_LIVE_TOKEN_TOTP_SEED", "why": "it is not base32"}],
        "waiting_for": null,
        "expected_ts": null,
        "reason": null,
        "since_ts": null,
        "last_price": null,
        "underlyings": [],
        "snapshots": [],
        "warnings": [],
    });
    assert_eq!(view, expected);
}

#[test]
fn what_stands_is_told_in_the_contracts_words() {
    let live = open_desk();
    let hours = monday();
    live.stand(Standing {
        state: State::Live,
        waiting_for: Some(For::List),
        expected: Some(hours.list_missed_at()),
        reason: Some("not_set_up"),
        since: Some(hours.open),
        last_price: Some(LastPrice {
            at: hours.open + Duration::seconds(7),
            from: From::File,
        }),
    });
    let view = live.view(Reader::Admin, hours.open + Duration::seconds(9));
    assert_eq!(view["opens_ts"], 1_798_429_500_000_i64);
    assert_eq!(view["closes_ts"], millis(hours.close));
    assert_eq!(view["state"], "live");
    assert_eq!(view["waiting_for"], "list");
    assert_eq!(view["expected_ts"], millis(hours.list_missed_at()));
    assert_eq!(view["reason"], "not_set_up");
    assert_eq!(view["since_ts"], millis(hours.open));
    let price = json!({"ts": millis(hours.open) + 7_000, "from": "file"});
    assert_eq!(view["last_price"], price);
}

#[test]
fn an_index_is_turned_on_only_while_the_day_is_open() {
    let live = Live::of(&off(), None);
    let nifty = named("NIFTY");
    let refused = |state| Err(NotTurnedOn::NotOpen(state));
    assert_eq!(live.turn_on(nifty), refused(State::Waiting));
    live.begin(Today::Session(monday()));
    for state in [State::Off, State::NoSession, State::Stopped, State::Closed] {
        live.stand(standing(state));
        assert_eq!(live.turn_on(nifty), refused(state));
    }
    assert!(live.turned_on().is_empty());
    for state in [State::Waiting, State::Live] {
        live.stand(standing(state));
        assert_eq!(live.turn_on(nifty), Ok(()));
    }
    assert_eq!(live.turned_on(), [nifty]);
    let view = live.view(Reader::Admin, monday().open);
    let expected = json!([{"underlying": "NIFTY", "expiry": null, "minutes": 0,
        "missing_minutes": [], "refused": null}]);
    assert_eq!(view["underlyings"], expected);
}

#[test]
fn a_stock_and_india_vix_are_not_turned_on() {
    let live = open_desk();
    for name in ["RELIANCE", "INDIAVIX"] {
        assert_eq!(live.turn_on(named(name)), Err(NotTurnedOn::NotAnIndex));
    }
}

#[test]
fn a_new_day_begins_empty_and_the_same_day_goes_on() {
    let live = open_desk();
    live.turn_on(named("NIFTY")).unwrap();
    live.begin(Today::Session(monday()));
    assert_eq!(live.turned_on().len(), 1);
    live.begin(Today::NoSession(MONDAY.next_day().unwrap()));
    assert!(live.turned_on().is_empty());
    assert_eq!(live.standing(), Standing::UNKNOWN);
}

#[test]
fn the_newest_second_is_the_one_farther_on_whoever_told_it() {
    let live = open_desk();
    let nifty = named("NIFTY");
    let at = |second, index| {
        let closes = Closes {
            index: Some(index),
            vix: None,
        };
        Some(Newest { second, closes })
    };
    let closes = Closes::default();
    let unknown = Some(Newest { second: 99, closes });
    assert_eq!(live.newest(nifty), None);
    for (told, expected) in [
        (at(10, 1.0), at(10, 1.0)),
        (at(9, 2.0), at(10, 1.0)),
        (at(10, 3.0), at(10, 1.0)),
        (None, at(10, 1.0)),
        (unknown, at(10, 1.0)),
        (at(11, 4.0), at(11, 4.0)),
    ] {
        live.reach(nifty, told);
        assert_eq!(live.newest(nifty), expected);
    }
    live.begin(Today::NoSession(MONDAY.next_day().unwrap()));
    assert_eq!(live.newest(nifty), None);
}

#[test]
fn the_names_and_the_token_services_words_are_for_the_admin_alone() {
    let live = open_desk();
    live.stand(Standing {
        reason: Some("locked"),
        ..standing(State::Live)
    });
    live.warn(LINE_ERROR, "the broker's own words");
    live.warn("list_downloaded", "NFO");
    let now = monday().open;
    let admins = live.view(Reader::Admin, now);
    assert_eq!(admins["reason"], "locked");
    assert_eq!(admins["missing_settings"], json!(["SSP_LIVE_TOKEN_URL"]));
    assert_eq!(admins["warnings"].as_array().unwrap().len(), 2);
    let others = live.view(Reader::Others, now);
    assert_eq!(others["reason"], "line_lost");
    assert_eq!(
        (&others["missing_settings"], &others["unusable_settings"]),
        (&json!([]), &json!([]))
    );
    assert_eq!(
        others["warnings"],
        json!([{"name": "list_downloaded", "of": "NFO"}])
    );
    assert_eq!(
        others.as_object().unwrap().len(),
        admins.as_object().unwrap().len()
    );
}

#[test]
fn a_warning_is_told_once_and_ten_of_a_name_at_most() {
    let live = open_desk();
    assert!(live.warn(LINE_ERROR, "0"));
    assert!(!live.warn(LINE_ERROR, "0"));
    let told = (1..50).filter(|text| live.warn(LINE_ERROR, text.to_string()));
    assert_eq!(told.count(), 9);
    assert!(live.warn("list_missing", "BFO"));
    let view = live.view(Reader::Admin, monday().open);
    assert_eq!(view["warnings"].as_array().unwrap().len(), 11);
}

#[test]
fn the_lines_prices_stand_until_the_file_is_more_than_five_seconds_farther() {
    let live = open_desk();
    let nifty = named("NIFTY");
    let of = |second| {
        Some(Quotes {
            expiry: MONDAY,
            second,
            index: None,
            vix: None,
            strikes: Vec::new(),
        })
    };
    let told = || {
        let (from, quotes) = live.quotes(nifty)?;
        Some((from, quotes.second))
    };
    assert_eq!(told(), None);
    for (from, second, expected) in [
        (From::File, 90, (From::File, 90)),
        (From::Line, 85, (From::Line, 85)),
        (From::File, 91, (From::File, 91)),
        (From::Line, 92, (From::Line, 92)),
        (From::File, 97, (From::Line, 92)),
        (From::File, 98, (From::File, 98)),
    ] {
        live.quote(nifty, from, of(second));
        assert_eq!(told(), Some(expected));
        live.quote(nifty, from, None);
        assert_eq!(told(), Some(expected), "what is not there takes nothing");
    }
    live.begin(Today::NoSession(MONDAY.next_day().unwrap()));
    assert_eq!(told(), None);
}
