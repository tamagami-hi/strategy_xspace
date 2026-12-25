use super::tests::{built, charges, entry, fixture_of, lots, reasons, sessions};
use super::*;
use crate::archive::support::{MATRIX_FILES, archive_copy, three_roots};
use crate::instrument::InstrumentKey;
use crate::scan::support::{frozen_keys, scanned};
use serde_json::json;
use time::macros::date;

#[test]
fn a_range_without_a_matrix_day_lists_its_instruments_without_days() {
    let fixture = fixture_of(three_roots());
    let september = Query {
        from: Some(date!(2026 - 09 - 01)),
        to: Some(date!(2026 - 09 - 01)),
        include_untrusted_days: false,
    };
    let all = built(&fixture, (&lots(), &charges(), &sessions()), september);
    let nifty = &entry(&all, "NIFTY")["instruments"];
    assert_eq!(
        nifty[1],
        json!({"instrument": "spot", "source": "INDICES_FnO", "canonical": false,
               "first_date": null, "last_date": null, "days": 0})
    );
    assert_eq!(
        nifty[3]["reasons"],
        json!([{"code": "no_days", "instrument": "futures", "from": "2026-09-01", "to": "2026-09-01",
                "message": "the archive holds no futures day of NIFTY from 2026-09-01 to 2026-09-01"}])
    );
    let codes = |instrument| reasons(&all, "ABB", instrument)[0]["code"].clone();
    assert_eq!(
        (codes("futures"), codes("equity")),
        (json!("no_days"), json!("no_days"))
    );
    assert_eq!(entry(&all, "ABB")["backtestable"], false);
    assert_eq!(entry(&all, "BANKNIFTY")["backtestable"], true);
}

#[test]
fn an_index_only_the_index_fno_matrix_holds_is_listed_without_a_chain() {
    let archive = archive_copy(&[MATRIX_FILES[0]]);
    std::fs::create_dir_all(archive.path().join("INDICES")).unwrap();
    let fixture = fixture_of(archive);
    let all = built(
        &fixture,
        (&lots(), &charges(), &sessions()),
        Query::default(),
    );
    let names: Vec<&str> = all["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|found| found["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["BANKNIFTY", "NIFTY", "SENSEX"]);
    let nifty = entry(&all, "NIFTY");
    let listed: Vec<(&str, &str)> = nifty["instruments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|found| {
            let source = found["source"].as_str().unwrap();
            (found["instrument"].as_str().unwrap(), source)
        })
        .collect();
    assert_eq!(
        listed,
        [("spot", "INDICES_FnO"), ("futures", "INDICES_FnO")]
    );
    assert_eq!(
        (
            &nifty["untrusted_days"],
            &nifty["unscanned_days"],
            &nifty["backtestable"]
        ),
        (&json!([]), &json!([]), &json!(true))
    );
}

fn kept_holdings(query: &Query) -> Holdings {
    let mut holdings = Holdings::default();
    let of_a_matrix = |source: &str| [INDICES_FNO, STOCKS].contains(&source);
    let kept: Vec<(Date, InstrumentKey)> = frozen_keys()
        .into_iter()
        .filter(|held| of_a_matrix(&held.source))
        .map(|held| (held.date, InstrumentKey::parse(&held.key).unwrap()))
        .collect();
    let nearer = |date: Date, key: &InstrumentKey| {
        let own = kept.iter().filter(|(day, one)| {
            let same = (*day, one.kind(), one.name()) == (date, key.kind(), key.name());
            same && one.expiry() < key.expiry()
        });
        own.count()
    };
    for (date, key) in &kept {
        let name = key.name().to_string();
        let index = || Underlying::from_name(&name).unwrap();
        let entry = match key.kind() {
            Kind::Idx if name == INDIA_VIX => continue,
            Kind::Idx => holdings.index_spots.entry(index()).or_default(),
            Kind::Fut => holdings.index_futures.entry(index()).or_default(),
            Kind::Eq => holdings.equities.entry(name).or_default(),
            Kind::Sfut => holdings.stock_futures.entry(name).or_default(),
            Kind::Opt | Kind::Sopt => continue,
        };
        if query.holds(*date) {
            entry.days.insert(*date);
            let expiry = key.expiry();
            entry
                .listed
                .extend(expiry.map(|expiry| (expiry, nearer(*date, key))));
        }
    }
    holdings
}

#[test]
fn the_matrix_days_hold_the_kept_holdings_over_each_range() {
    let archive = three_roots();
    let (_, matrix) = scanned(archive.path());
    let october = Query {
        from: Some(date!(2026 - 10 - 29)),
        to: Some(date!(2026 - 10 - 29)),
        include_untrusted_days: false,
    };
    let september = Query {
        from: Some(date!(2026 - 09 - 01)),
        to: Some(date!(2026 - 09 - 30)),
        include_untrusted_days: false,
    };
    for query in [Query::default(), october, september] {
        let held = holdings(&matrix, &query);
        assert_eq!(held, kept_holdings(&query), "{query:?}");
    }
    let held = holdings(&matrix, &september);
    assert!(!held.stocks().is_empty());
    assert!(held.equities.values().all(|one| one.days.is_empty()));
    let all = holdings(&matrix, &Query::default());
    assert!(
        all.stock_futures
            .values()
            .any(|one| one.listed.iter().any(|(_, slot)| *slot == 2))
    );
}

#[test]
fn a_day_s_three_nearest_futures_take_the_slots_a_strategy_can_name() {
    let listed = [
        date!(2026 - 10 - 27),
        date!(2026 - 11 - 24),
        date!(2026 - 12 - 29),
        date!(2027 - 01 - 26),
    ];
    let slots: Vec<Listed> = by_slot(&listed).collect();
    assert_eq!(slots, [(listed[0], 0), (listed[1], 1), (listed[2], 2)]);
    assert_eq!(by_slot(&[]).count(), 0);
}
