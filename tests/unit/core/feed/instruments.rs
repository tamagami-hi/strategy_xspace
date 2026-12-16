use super::*;
use crate::archive::support::fixtures;
use crate::calendar::days::index_days;
use crate::feed::series::tests::{combined, feed, stored};
use crate::scan::support::{records, scan_index};
use crate::scan::{ScanKind, ScanState};
use std::collections::BTreeSet;
use std::path::Path;
use time::macros::date;

fn key(text: &str) -> InstrumentKey {
    InstrumentKey::parse(text).unwrap()
}

fn query(underlying: &str, date: Option<Date>) -> InstrumentQuery {
    InstrumentQuery {
        underlying: underlying.to_string(),
        date,
        expiry: None,
        kind: None,
        q: None,
        limit: 100_000,
        after: None,
    }
}

fn held_on(archive: &Path, date: Date, name: &str) -> Vec<Holding> {
    let matrix = records(archive).into_iter().filter(|record| {
        (record.date, record.kind, record.state)
            == (date, ScanKind::ArchiveMatrix, ScanState::Accepted)
    });
    let holdings = matrix.flat_map(|record| record.holdings.unwrap_or_default());
    holdings.filter(|held| held.key.name() == name).collect()
}

fn keys_of(page: &InstrumentPage) -> Vec<InstrumentKey> {
    page.rows.iter().map(|row| row.key).collect()
}

#[test]
fn a_day_lists_its_own_contracts() {
    let date = date!(2026 - 10 - 29);
    let archive = combined("2026-10-29", &["", ".p2"]);
    let cache = tempfile::tempdir().unwrap();
    stored(archive.path(), cache.path(), date);
    let (days, scans) = (
        index_days(archive.path()).unwrap(),
        scan_index(archive.path()),
    );
    let listed = Listed {
        days: &days,
        scans: &scans,
    };
    let plain = feed(archive.path().to_path_buf(), None);
    let wrapped = feed(archive.path().to_path_buf(), Some(cache.path()));
    assert!(
        wrapped
            .stored_source(Origin::Chain(Underlying::from_name("NIFTY").unwrap()), date)
            .is_some()
    );
    let asked = query("NIFTY", Some(date));
    let from_archive = plain.instruments(&asked, listed, &[]).unwrap();
    let from_store = wrapped.instruments(&asked, listed, &[]).unwrap();
    assert_eq!(keys_of(&from_store), keys_of(&from_archive));
    let found = keys_of(&from_archive);
    assert!(found.len() > 100, "{}", found.len());
    assert!(found.contains(&key("IDX:NSE:NIFTY")));
    assert!(found.iter().all(|key| key.name() == "NIFTY"));
    assert!(found.iter().any(|key| key.kind() == Kind::Opt));
    let held = held_on(archive.path(), date, "NIFTY");
    assert!(held.iter().any(|held| held.key.kind() == Kind::Fut));
    let whole = plain.instruments(&asked, listed, &held).unwrap();
    for holding in &held {
        let row = whole
            .rows
            .iter()
            .find(|row| row.key == holding.key)
            .unwrap();
        assert_eq!(row.broker_token, holding.kite_token);
    }
    let vix = plain
        .instruments(&query("INDIAVIX", Some(date)), listed, &[])
        .unwrap();
    assert_eq!(keys_of(&vix), [key("IDX:NSE:INDIAVIX")]);
}

#[test]
fn the_listing_runs_in_key_order() {
    let wide = key("OPT:NFO:NIFTY:2026-11-03:2420000:CE");
    let narrow = key("OPT:NFO:NIFTY:2026-11-03:990000:CE");
    let held = [wide, narrow].map(|key| Holding {
        key,
        kite_token: None,
        lot: None,
    });
    let (days, scans) = (Vec::new(), ScanIndex::default());
    let listed = Listed {
        days: &days,
        scans: &scans,
    };
    let plain = feed(fixtures().join("archive"), None);
    let page = plain
        .instruments(&query("NIFTY", Some(date!(2020 - 01 - 01))), listed, &held)
        .unwrap();
    assert_eq!(keys_of(&page), [narrow, wide]);
}

#[test]
fn the_cursor_resumes_after_its_key() {
    let date = date!(2026 - 10 - 29);
    let archive = combined("2026-10-29", &["", ".p2"]);
    let (days, scans) = (
        index_days(archive.path()).unwrap(),
        scan_index(archive.path()),
    );
    let listed = Listed {
        days: &days,
        scans: &scans,
    };
    let plain = feed(archive.path().to_path_buf(), None);
    let held = held_on(archive.path(), date, "NIFTY");
    let whole = plain
        .instruments(&query("NIFTY", Some(date)), listed, &held)
        .unwrap();
    assert_eq!(whole.next_after, None);
    let (mut seen, mut after) = (Vec::new(), None);
    loop {
        let asked = InstrumentQuery {
            limit: 37,
            after,
            ..query("NIFTY", Some(date))
        };
        let page = plain.instruments(&asked, listed, &held).unwrap();
        if let (Some(cursor), Some(first)) = (after, page.rows.first()) {
            assert!(first.key > cursor);
        }
        seen.extend(page.rows);
        after = page.next_after;
        if after.is_none() {
            break;
        }
        assert_eq!(after, seen.last().map(|row| row.key));
    }
    assert_eq!(seen, whole.rows);
}

#[test]
fn an_expiry_lists_each_of_its_days() {
    let archive = fixtures().join("archive");
    let (days, scans) = (index_days(&archive).unwrap(), scan_index(&archive));
    let listed = Listed {
        days: &days,
        scans: &scans,
    };
    let plain = feed(archive.clone(), None);
    let nifty = |day: &&IndexDay| day.files.underlying.name() == "NIFTY";
    let expiries: BTreeSet<Date> = days
        .iter()
        .filter(nifty)
        .filter_map(IndexDay::expiry_date)
        .collect();
    let mut compared = 0;
    for expiry in expiries {
        let dates = listed.chain_days("NIFTY", Some(expiry));
        let mut united = BTreeSet::new();
        for date in &dates {
            let asked = InstrumentQuery {
                expiry: Some(expiry),
                ..query("NIFTY", Some(*date))
            };
            united.extend(keys_of(&plain.instruments(&asked, listed, &[]).unwrap()));
        }
        let asked = InstrumentQuery {
            expiry: Some(expiry),
            ..query("NIFTY", None)
        };
        let listed_keys = keys_of(&plain.instruments(&asked, listed, &[]).unwrap());
        assert_eq!(
            listed_keys,
            united.into_iter().collect::<Vec<_>>(),
            "{expiry}"
        );
        assert!(listed_keys.iter().all(|key| key.expiry() == Some(expiry)));
        compared += usize::from(dates.len() > 1 && !listed_keys.is_empty());
    }
    assert!(compared > 0);
}

#[test]
fn a_listing_needs_an_underlying_and_a_date_or_an_expiry() {
    let day = Some(date!(2026 - 10 - 29));
    assert_eq!(missing(None, None, None), [UNDERLYING_NEEDED, DAY_NEEDED]);
    assert_eq!(missing(Some(""), day, None), [UNDERLYING_NEEDED]);
    assert_eq!(missing(Some("NIFTY"), None, None), [DAY_NEEDED]);
    assert!(missing(Some("NIFTY"), None, day).is_empty());
    assert!(missing(Some("NIFTY"), day, day).is_empty());
}

#[test]
fn a_kind_matches_its_own_kind_only() {
    let date = date!(2026 - 10 - 29);
    let archive = combined("2026-10-29", &["", ".p2"]);
    let (days, scans) = (
        index_days(archive.path()).unwrap(),
        scan_index(archive.path()),
    );
    let listed = Listed {
        days: &days,
        scans: &scans,
    };
    let plain = feed(archive.path().to_path_buf(), None);
    let of = |name: &str, kind: Kind| {
        let asked = InstrumentQuery {
            kind: Some(kind),
            ..query(name, Some(date))
        };
        keys_of(
            &plain
                .instruments(&asked, listed, &held_on(archive.path(), date, name))
                .unwrap(),
        )
    };
    let stock_futures = of("M&M", Kind::Sfut);
    assert!(!stock_futures.is_empty());
    assert!(stock_futures.iter().all(|key| key.kind() == Kind::Sfut));
    assert!(of("M&M", Kind::Fut).is_empty());
    let index_futures = of("NIFTY", Kind::Fut);
    assert!(!index_futures.is_empty());
    assert!(index_futures.iter().all(|key| key.kind() == Kind::Fut));
    assert!(of("NIFTY", Kind::Sfut).is_empty());
    assert_eq!(of("M&M", Kind::Eq), [key("EQ:NSE:M&M")]);
    assert_eq!(kind_named("XX").unwrap_err().code(), "bad_request");
    assert_eq!(kind_named("SOPT"), Ok(Kind::Sopt));
}

#[test]
fn free_text_matches_each_word_against_the_key() {
    let date = date!(2026 - 10 - 29);
    let archive = combined("2026-10-29", &["", ".p2"]);
    let (days, scans) = (
        index_days(archive.path()).unwrap(),
        scan_index(archive.path()),
    );
    let listed = Listed {
        days: &days,
        scans: &scans,
    };
    let plain = feed(archive.path().to_path_buf(), None);
    let worded = |q: &str| {
        let asked = InstrumentQuery {
            q: Some(q.to_string()),
            ..query("NIFTY", Some(date))
        };
        keys_of(&plain.instruments(&asked, listed, &[]).unwrap())
    };
    let ce = worded("nifty 24200 ce 2026-11-03");
    assert_eq!(ce, [key("OPT:NFO:NIFTY:2026-11-03:2420000:CE")]);
    assert!(worded(&i64::MAX.to_string()).is_empty());
}

#[test]
fn a_row_is_dated_by_its_accepted_chain_days_and_its_matrix_span() {
    let archive = fixtures().join("archive");
    let (days, scans) = (index_days(&archive).unwrap(), scan_index(&archive));
    let listed = Listed {
        days: &days,
        scans: &scans,
    };
    let row = |text: &str| InstrumentRow {
        key: key(text),
        first_date: None,
        last_date: None,
        broker_token: None,
    };
    let nifty_days = listed.chain_days("NIFTY", None);
    assert!(nifty_days.len() > 1);
    let first = *nifty_days.iter().min().unwrap();
    let last = *nifty_days.iter().max().unwrap();
    let future = key("FUT:NFO:NIFTY:2026-11-24");
    let spans = Spans::from([(future, (date!(2026 - 10 - 29), date!(2026 - 11 - 20)))]);
    let mut rows = [
        row("IDX:NSE:NIFTY"),
        row("IDX:NSE:INDIAVIX"),
        row("FUT:NFO:NIFTY:2026-11-24"),
        row("EQ:NSE:ABB"),
    ];
    listed.dated(&mut rows, &spans);
    assert_eq!(
        (rows[0].first_date, rows[0].last_date),
        (Some(first), Some(last))
    );
    assert_eq!(
        (rows[1].first_date, rows[1].last_date),
        (Some(first), Some(last))
    );
    assert_eq!(rows[2].first_date, Some(date!(2026 - 10 - 29)));
    assert_eq!(rows[2].last_date, Some(date!(2026 - 11 - 20)));
    assert_eq!((rows[3].first_date, rows[3].last_date), (None, None));
    let unread = ScanIndex::default();
    let blind = Listed {
        days: &days,
        scans: &unread,
    };
    let mut spot = [row("IDX:NSE:NIFTY")];
    blind.dated(&mut spot, &Spans::new());
    assert_eq!(spot[0].first_date, None);
}

#[test]
fn a_chain_held_key_is_found_and_an_absent_strike_is_not() {
    let archive = fixtures().join("archive");
    let (days, scans) = (index_days(&archive).unwrap(), scan_index(&archive));
    let listed = Listed {
        days: &days,
        scans: &scans,
    };
    let plain = feed(archive.clone(), None);
    let date = date!(2026 - 10 - 29);
    let asked = InstrumentQuery {
        kind: Some(Kind::Opt),
        ..query("NIFTY", Some(date))
    };
    let option = plain.instruments(&asked, listed, &[]).unwrap().rows[0].key;
    assert_eq!(plain.holds(&option, listed), Ok(true));
    assert_eq!(plain.holds(&key("IDX:NSE:NIFTY"), listed), Ok(true));
    assert_eq!(
        plain.holds(&key("OPT:NFO:NIFTY:2026-11-03:100:CE"), listed),
        Ok(false)
    );
    assert_eq!(plain.holds(&key("EQ:NSE:ABB"), listed), Ok(false));
}
