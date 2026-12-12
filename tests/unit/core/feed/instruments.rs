use super::*;
use crate::archive::support::fixtures;
use crate::registry::log::read_log;
use std::fs;
use std::sync::Arc;
use time::macros::date;

fn feed() -> Feed {
    let log = fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap();
    Feed {
        archive: fixtures().join("archive"),
        store: None,
        registry: Arc::new(read_log(&log).registry),
    }
}

fn query() -> InstrumentQuery {
    InstrumentQuery {
        limit: 100,
        ..InstrumentQuery::default()
    }
}

#[test]
fn free_text_matches_each_word_against_the_key() {
    let feed = feed();
    let asked = InstrumentQuery {
        q: Some("nifty 24200 ce 2026-11-03".to_string()),
        ..query()
    };
    let page = feed.instruments(&asked);
    assert_eq!(page.rows.len(), 1);
    let row = &page.rows[0];
    assert_eq!(row.instrument.security_id, Some(72));
    assert_eq!(
        row.instrument.key.spelling(),
        "OPT:NFO:NIFTY:2026-11-03:2420000:CE"
    );
    assert!(row.first_date.is_some() && row.first_date <= row.last_date);
}

#[test]
fn a_number_past_any_strike_matches_nothing() {
    let feed = feed();
    let asked = InstrumentQuery {
        q: Some(i64::MAX.to_string()),
        ..query()
    };
    assert!(feed.instruments(&asked).rows.is_empty());
}

#[test]
fn each_filter_narrows_the_list_to_what_it_names() {
    let feed = feed();
    let of = |asked: InstrumentQuery| feed.instruments(&asked).rows;
    let indices = of(InstrumentQuery {
        kind: Some(KindFilter::Index),
        ..query()
    });
    assert!(!indices.is_empty());
    assert!(indices.iter().all(|row| matches!(
        row.instrument.key.kind(),
        SecurityKind::IndexSpot | SecurityKind::IndiaVix
    )));
    let named = of(InstrumentQuery {
        underlying: Some("BANKNIFTY".to_string()),
        ..query()
    });
    assert!(
        named
            .iter()
            .all(|row| row.instrument.key.symbol() == "BANKNIFTY")
    );
    let expiring = of(InstrumentQuery {
        expiry: Some(date!(2026 - 11 - 03)),
        ..query()
    });
    assert!(
        expiring
            .iter()
            .all(|row| { row.instrument.key.expiry() == Some(date!(2026 - 11 - 03)) })
    );
    let alive = of(InstrumentQuery {
        date: Some(date!(2020 - 01 - 01)),
        ..query()
    });
    assert!(alive.is_empty());
}

#[test]
fn the_cursor_returns_every_row_exactly_once() {
    let feed = feed();
    let whole = feed
        .instruments(&InstrumentQuery {
            limit: usize::MAX,
            kind: Some(KindFilter::Option),
            ..InstrumentQuery::default()
        })
        .rows;
    assert!(whole.len() > 10);
    let (mut seen, mut after) = (Vec::new(), None);
    loop {
        let page = feed.instruments(&InstrumentQuery {
            limit: 7,
            kind: Some(KindFilter::Option),
            after,
            ..InstrumentQuery::default()
        });
        seen.extend(page.rows);
        after = page.next_after;
        if after.is_none() {
            break;
        }
    }
    assert_eq!(seen, whole);
}

#[test]
fn one_instrument_answers_by_id_or_key_with_its_token_and_a_new_key_has_none() {
    let feed = feed();
    let stock = feed
        .instruments(&InstrumentQuery {
            kind: Some(KindFilter::Equity),
            ..query()
        })
        .rows
        .remove(0);
    let id = stock.instrument.security_id.unwrap().to_string();
    let (row, token) = feed.instrument(&id).unwrap();
    assert_eq!(row, stock);
    assert!(token.is_some());
    let (row, token) = feed
        .instrument("OPT:NFO:NIFTY:2031-01-01:2420000:CE")
        .unwrap();
    assert_eq!(row.instrument.security_id, None);
    assert_eq!(row.first_date, None);
    assert_eq!(token, None);
    assert_eq!(
        feed.instrument("nothing").unwrap_err().code(),
        "unknown_security"
    );
    assert_eq!(KindFilter::parse("XX").unwrap_err().code(), "bad_request");
}

#[test]
fn a_candle_only_instrument_is_listed_without_seconds_and_candle_days_are_not_archived_days() {
    let log = fs::read(fixtures().join("registry/registry.v1.candles.log")).unwrap();
    let feed = Feed {
        registry: Arc::new(read_log(&log).registry),
        ..feed()
    };
    let asked = InstrumentQuery {
        q: Some("TCS".to_string()),
        ..query()
    };
    let page = feed.instruments(&asked);
    assert_eq!(page.rows.len(), 1);
    let row = &page.rows[0];
    assert_eq!(row.instrument.security_id, Some(282));
    assert_eq!(
        (row.first_date, row.last_date, row.has_seconds),
        (None, None, false)
    );
    let (found, _) = feed.instrument("EQ:NSE:TCS").unwrap();
    assert_eq!(found, *row);
    let (nifty, _) = feed.instrument("IDX:NSE:NIFTY").unwrap();
    assert!(nifty.has_seconds);
    assert_eq!(nifty.first_date, Some(date!(2026 - 08 - 27)));
    let (unregistered, _) = feed.instrument("FUT:NFO:NIFTY:2031-01-30").unwrap();
    assert_eq!(unregistered.instrument.security_id, None);
    assert!(unregistered.has_seconds);
    let on_a_candle_day = InstrumentQuery {
        date: Some(date!(2018 - 03 - 01)),
        ..query()
    };
    assert!(feed.instruments(&on_a_candle_day).rows.is_empty());
}
