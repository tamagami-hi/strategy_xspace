use super::*;
use crate::archive::support::write_day_file;
use crate::backtest::support::{Bench, edited, example};
use crate::calendar::days::index_days;
use crate::catalogue::build::{Inputs, Query, build_catalogue};
use crate::costs::support::seeded_charges;
use serde_json::{Value, json};

fn catalogue(bench: &Bench) -> Catalogue {
    let days = index_days(&bench.archive).unwrap();
    let inputs = Inputs {
        days: &days,
        registry: &bench.registry,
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
