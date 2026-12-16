use super::*;
use crate::archive::support::write_day_file;
use crate::backtest::support::{Bench, edited, example};
use crate::calendar::days::index_days;
use crate::catalogue::build::{Inputs, Query, build_catalogue};
use crate::costs::support::seeded_charges;
use crate::scan::support::scanned;
use crate::spec::document::DteBasis;
use serde_json::{Value, json};
use time::macros::date;

fn catalogue(bench: &Bench) -> Catalogue {
    let days = index_days(&bench.archive).unwrap();
    let (scans, matrix) = scanned(&bench.archive);
    let inputs = Inputs {
        days: &days,
        scans: &scans,
        matrix: &matrix,
        lot_sizes: &bench.lot_sizes,
        charges: seeded_charges(),
        sessions: &bench.sessions,
    };
    build_catalogue(&inputs, &Query::default(), 0)
}

fn named(name: &str) -> Document {
    edited(|json| json["underlying"]["name"] = Value::from(name))
}

fn found(issues: &[Issue]) -> Vec<(&str, &str)> {
    issues
        .iter()
        .map(|issue| (issue.code, issue.path.as_str()))
        .collect()
}

fn codes(reasons: &[Reason]) -> Vec<&str> {
    reasons.iter().map(|reason| reason.code).collect()
}

#[test]
fn a_name_the_catalogue_does_not_list_under_its_kind_is_e_underlying() {
    let bench = Bench::archive();
    let listed_names = catalogue(&bench);
    let issues = check_underlying(&named("NIFTYX"), &listed_names);
    assert_eq!(found(&issues), [("E_UNDERLYING", "/underlying/name")]);
    assert_eq!(issues[0].message, "the archive holds no index named NIFTYX");
    let stock = edited(|json| json["underlying"] = json!({ "type": "stock", "symbol": "NIFTY" }));
    let issues = check_underlying(&stock, &listed_names);
    assert_eq!(found(&issues), [("E_UNDERLYING", "/underlying/symbol")]);
    assert_eq!(issues[0].message, "the archive holds no stock named NIFTY");
}

#[test]
fn an_underlying_listed_but_not_backtestable_is_w_not_backtestable_with_its_reasons() {
    let mut bench = Bench::archive();
    write_day_file(
        &bench.archive,
        "NIFTYNXT50",
        "2026-10-29",
        "2026-10-29",
        &[],
    );
    bench.lot_sizes.retain(|row| row.underlying != "SENSEX");
    let listed_names = catalogue(&bench);
    let unclassified = check_underlying(&named("NIFTYNXT50"), &listed_names);
    assert_eq!(
        found(&unclassified),
        [("W_NOT_BACKTESTABLE", "/underlying")]
    );
    assert_eq!(
        unclassified[0].message,
        "NIFTYNXT50 cannot be backtested: unclassified: NIFTYNXT50 is in the archive, but no exchange is classified for it"
    );
    let unlotted = check_underlying(&named("SENSEX"), &listed_names);
    assert_eq!(
        unlotted[0].message,
        "SENSEX cannot be backtested: no_lot_size: no index_option lot size of SENSEX applies to the contract expiring on 2026-10-29"
    );
    let vix = check_underlying(&named("INDIAVIX"), &listed_names);
    assert_eq!(
        vix[0].message,
        "INDIAVIX cannot be backtested: no_tradable_instrument: INDIAVIX has no option, future or equity in the archive"
    );
    assert!(
        unclassified
            .iter()
            .chain(&unlotted)
            .chain(&vix)
            .all(Issue::is_warning)
    );
}

#[test]
fn a_backtestable_underlying_has_no_issue_and_its_reasons_are_its_traded_instruments() {
    let mut bench = Bench::archive();
    write_day_file(
        &bench.archive,
        "NIFTYNXT50",
        "2026-10-29",
        "2026-10-29",
        &[],
    );
    bench.lot_sizes.retain(|row| row.underlying != "SENSEX");
    let listed_names = catalogue(&bench);
    assert_eq!(check_underlying(&example(), &listed_names), []);
    let entry = listed(&example(), &listed_names).unwrap();
    assert_eq!((entry.name.as_str(), entry.kind), ("NIFTY", "index"));
    assert_eq!(reasons(&example(), entry), []);
    let nxt = named("NIFTYNXT50");
    assert_eq!(
        codes(&reasons(&nxt, listed(&nxt, &listed_names).unwrap())),
        ["unclassified"]
    );
    let vix = named("INDIAVIX");
    assert_eq!(
        codes(&reasons(&vix, listed(&vix, &listed_names).unwrap())),
        ["no_tradable_instrument"]
    );
    assert!(listed(&named("NIFTYX"), &listed_names).is_none());
}

fn held_from(entry_dte: i64, exit_dte: i64) -> Document {
    edited(|json| {
        json["strategy_type"] = json!({
            "type": "positional", "entry_dte": entry_dte, "exit_dte": exit_dte, "exit_at": "15:15:00"
        });
        json["timing"]["exit_time"] = Value::Null;
    })
}

fn weekend_warnings(issues: &[Issue]) -> Vec<(&str, &str)> {
    let warned = issues
        .iter()
        .filter(|issue| issue.code == "W_DTE_NO_SESSION");
    warned
        .map(|issue| (issue.path.as_str(), issue.message.as_str()))
        .collect()
}

#[test]
fn a_positional_dte_on_a_weekend_is_counted_against_each_expiry_the_archive_holds() {
    let bench = Bench::archive();
    write_day_file(&bench.archive, "NIFTY", "2026-10-30", "2026-11-05", &[]);
    let listed_names = catalogue(&bench);
    let entry = listed(&example(), &listed_names).unwrap();
    assert_eq!(
        entry.option_expiries,
        [
            date!(2026 - 09 - 01),
            date!(2026 - 11 - 03),
            date!(2026 - 11 - 05)
        ]
    );
    let thursday_only = check_underlying(&held_from(5, 1), &listed_names);
    assert_eq!(
        weekend_warnings(&thursday_only),
        [(
            "/strategy_type/entry_dte",
            "in 1 of the 3 expiries the archive holds for NIFTY (2026-11-05), this DTE falls on a weekend, so that cycle has no session for it"
        )]
    );
    let tuesdays = check_underlying(&held_from(3, 0), &listed_names);
    assert_eq!(
        weekend_warnings(&tuesdays),
        [(
            "/strategy_type/entry_dte",
            "in 2 of the 3 expiries the archive holds for NIFTY (2026-09-01, 2026-11-03), this DTE falls on a weekend, so those cycles have no session for it"
        )]
    );
    assert_eq!(
        weekend_warnings(&check_underlying(&held_from(6, 1), &listed_names)),
        []
    );
    assert!(tuesdays.iter().all(Issue::is_warning));
}

#[test]
fn a_session_positional_dte_never_falls_on_a_weekend() {
    let bench = Bench::archive();
    write_day_file(&bench.archive, "NIFTY", "2026-10-30", "2026-11-05", &[]);
    let listed_names = catalogue(&bench);
    let mut sessions = held_from(3, 0);
    sessions.dte_basis = Some(DteBasis::Session);
    assert_eq!(
        weekend_warnings(&check_underlying(&sessions, &listed_names)),
        []
    );
}
