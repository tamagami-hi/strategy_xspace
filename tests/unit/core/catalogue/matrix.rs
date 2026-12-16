use super::*;
use crate::calendar::days::{IndexDay, index_days};
use crate::catalogue::build::build_catalogue;
use crate::registry::key::Key;
use crate::registry::log::{LOG_FILE, read_log};
use crate::registry::support::{MATRIX_FILES, archive_copy, matrix_rows, registered, three_roots};
use crate::registry::table::Registry;
use crate::scan::ScanIndex;
use crate::scan::support::scanned;
use crate::tables::{ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, LotSizeRow, SessionRow};
use serde_json::{Value, json};
use time::macros::{date, time};

struct Fixture {
    _archive: tempfile::TempDir,
    days: Vec<IndexDay>,
    scans: ScanIndex,
    matrix: MatrixDays,
}

fn fixture_of(archive: tempfile::TempDir) -> Fixture {
    let (scans, matrix) = scanned(archive.path());
    let days = index_days(archive.path()).unwrap();
    Fixture {
        _archive: archive,
        days,
        scans,
        matrix,
    }
}

fn lot(underlying: &str, kind: InstrumentKind, first_expiry: Date) -> LotSizeRow {
    LotSizeRow {
        id: 0,
        underlying: underlying.to_string(),
        instrument_kind: kind,
        lot_size: 50,
        first_expiry,
        verified: false,
    }
}

fn lots() -> Vec<LotSizeRow> {
    let since = date!(2025 - 01 - 01);
    let mut rows = Vec::new();
    for name in ["NIFTY", "BANKNIFTY", "SENSEX"] {
        rows.push(lot(name, InstrumentKind::IndexOption, since));
        rows.push(lot(name, InstrumentKind::IndexFuture, since));
    }
    for name in ["ABB", "M&M", "RELIANCE", "ZYDUSLIFE"] {
        rows.push(lot(name, InstrumentKind::StockFuture, since));
    }
    rows
}

fn charge(exchange: Exchange, kind: InstrumentKind, component: ChargeComponent) -> ChargeRow {
    ChargeRow {
        id: 0,
        exchange,
        instrument_kind: kind,
        component,
        side: ChargeSide::Sell,
        basis: ChargeBasis::Turnover,
        rate_ppb: 1_000,
        applies_to: None,
        effective_from: date!(2024 - 10 - 01),
        verified: false,
    }
}

fn charges() -> Vec<ChargeRow> {
    let mut rows = Vec::new();
    for exchange in Exchange::ALL {
        for kind in [InstrumentKind::IndexOption, InstrumentKind::IndexFuture] {
            rows.push(charge(exchange, kind, ChargeComponent::Stt));
        }
    }
    for kind in [
        InstrumentKind::StockFuture,
        InstrumentKind::EquityIntraday,
        InstrumentKind::EquityDelivery,
    ] {
        rows.push(charge(Exchange::Nse, kind, ChargeComponent::Stt));
    }
    rows
}

fn session(exchange: Exchange, segment: Segment) -> SessionRow {
    SessionRow {
        id: 0,
        exchange,
        segment,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 10 - 01),
        verified: false,
        on_date: None,
    }
}

fn sessions() -> Vec<SessionRow> {
    let mut rows: Vec<SessionRow> = Exchange::ALL
        .map(|exchange| session(exchange, Segment::Fo))
        .to_vec();
    rows.push(session(Exchange::Nse, Segment::Cm));
    rows
}

fn built(
    fixture: &Fixture,
    rows: (&[LotSizeRow], &[ChargeRow], &[SessionRow]),
    query: Query,
) -> Value {
    let inputs = Inputs {
        days: &fixture.days,
        scans: &fixture.scans,
        matrix: &fixture.matrix,
        lot_sizes: rows.0,
        charges: rows.1,
        sessions: rows.2,
    };
    serde_json::to_value(build_catalogue(&inputs, &query, 0)).unwrap()
}

fn entry<'a>(catalogue: &'a Value, name: &str) -> &'a Value {
    catalogue["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|found| found["name"] == name)
        .unwrap_or_else(|| panic!("{name} is not listed"))
}

fn reasons<'a>(catalogue: &'a Value, name: &str, instrument: &str) -> &'a Value {
    let instruments = entry(catalogue, name)["instruments"].as_array().unwrap();
    let found = instruments
        .iter()
        .find(|found| found["instrument"] == instrument);
    &found.unwrap_or_else(|| panic!("{name} has no {instrument}"))["reasons"]
}

#[test]
fn an_index_lists_its_index_fno_spot_and_futures_beside_its_chain() {
    let fixture = fixture_of(three_roots());
    let all = built(
        &fixture,
        (&lots(), &charges(), &sessions()),
        Query::default(),
    );
    let on_29 = json!("2026-10-29");
    assert_eq!(
        entry(&all, "NIFTY")["instruments"],
        json!([
            {"instrument": "spot", "source": "INDICES/NIFTY", "canonical": true,
             "first_date": "2026-08-27", "last_date": "2026-10-29", "days": 4},
            {"instrument": "spot", "source": "INDICES_FnO", "canonical": false,
             "first_date": on_29, "last_date": on_29, "days": 1},
            {"instrument": "options", "source": "INDICES/NIFTY",
             "first_date": "2026-08-27", "last_date": "2026-10-29", "days": 4, "trusted_days": 2,
             "backtestable": true, "reasons": []},
            {"instrument": "futures", "source": "INDICES_FnO",
             "first_date": on_29, "last_date": on_29, "days": 1,
             "backtestable": true, "reasons": []}
        ])
    );
    let banknifty = &entry(&all, "BANKNIFTY")["instruments"];
    assert_eq!(banknifty[2]["first_date"], "2026-09-01");
    assert_eq!(
        (&banknifty[3]["instrument"], &banknifty[3]["first_date"]),
        (&json!("futures"), &on_29)
    );
    let sensex = entry(&all, "SENSEX");
    assert_eq!(
        (
            &sensex["exchange"],
            &sensex["instruments"][3]["backtestable"]
        ),
        (&json!("BSE"), &json!(true))
    );
}

#[test]
fn every_stock_the_archive_holds_is_listed_after_the_indices_each_nse_s() {
    let fixture = fixture_of(three_roots());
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
    let stocks: BTreeSet<&str> = MATRIX_FILES[1..]
        .iter()
        .flat_map(|path| matrix_rows(path).iter())
        .map(|row| row["symbol"].as_str().unwrap())
        .collect();
    let mut want = vec!["BANKNIFTY", "INDIAVIX", "NIFTY", "SENSEX"];
    want.extend(stocks.iter());
    assert_eq!(names, want);
    assert_eq!(stocks.len(), 4);
    let on_29 = json!("2026-10-29");
    assert_eq!(
        entry(&all, "M&M"),
        &json!({
            "name": "M&M", "kind": "stock", "exchange": "NSE", "derivatives_segment": "NFO",
            "instruments": [
                {"instrument": "futures", "source": "STOCKS",
                 "first_date": on_29, "last_date": on_29, "days": 1,
                 "backtestable": true, "reasons": []},
                {"instrument": "equity", "source": "STOCKS",
                 "first_date": on_29, "last_date": on_29, "days": 1,
                 "backtestable": true, "reasons": []}],
            "untrusted_days": [], "unscanned_days": [],
            "backtestable": true, "reasons": [], "sources": ["seconds"],
            "minute_instruments": []
        })
    );
    for stock in stocks {
        let found = entry(&all, stock);
        assert_eq!(
            (&found["kind"], &found["exchange"]),
            (&json!("stock"), &json!("NSE")),
            "{stock}"
        );
    }
}

#[test]
fn an_equity_with_no_delivery_rows_is_named_as_having_none() {
    let fixture = fixture_of(three_roots());
    let mut charges = charges();
    charges.retain(|row| row.instrument_kind != InstrumentKind::EquityDelivery);
    let all = built(&fixture, (&lots(), &charges, &sessions()), Query::default());
    assert_eq!(
        reasons(&all, "M&M", "equity"),
        &json!([{"code": "no_charge_rate", "instrument": "equity", "exchange": "NSE",
                 "kind": "equity_delivery",
                 "message": "NSE has no equity_delivery charge rates"}])
    );
}

#[test]
fn a_missing_lot_size_charge_or_session_is_named_for_futures_and_equity() {
    let fixture = fixture_of(three_roots());
    let lots: Vec<LotSizeRow> = lots()
        .into_iter()
        .filter(|row| row.underlying != "M&M")
        .filter(|row| {
            !(row.underlying == "SENSEX" && row.instrument_kind != InstrumentKind::IndexOption)
        })
        .collect();
    let mut charges = charges();
    charges.retain(|row| row.instrument_kind != InstrumentKind::EquityIntraday);
    let mut late = charge(
        Exchange::Nse,
        InstrumentKind::EquityIntraday,
        ChargeComponent::Stt,
    );
    late.effective_from = date!(2026 - 11 - 01);
    charges.push(late);
    let fo_only: Vec<SessionRow> = sessions()
        .into_iter()
        .filter(|row| row.segment == Segment::Fo)
        .collect();
    let all = built(&fixture, (&lots, &charges, &fo_only), Query::default());
    assert_eq!(
        reasons(&all, "M&M", "futures"),
        &json!([{"code": "no_lot_size", "instrument": "futures", "kind": "stock_future",
                 "expiry": "2026-11-24",
                 "message": "no stock_future lot size of M&M applies to the contract expiring on 2026-11-24"}])
    );
    assert_eq!(
        reasons(&all, "M&M", "equity"),
        &json!([
            {"code": "no_charge_rate", "instrument": "equity", "exchange": "NSE",
             "kind": "equity_intraday", "component": "stt", "side": "sell", "date": "2026-10-29",
             "message": "no stt rate for sell on NSE equity_intraday is in force on 2026-10-29"},
            {"code": "no_session", "instrument": "equity", "exchange": "NSE", "segment": "cm",
             "date": "2026-10-29", "message": "no NSE cm session is in force on 2026-10-29"}
        ])
    );
    assert_eq!(entry(&all, "M&M")["backtestable"], false);
    assert_eq!(reasons(&all, "RELIANCE", "futures"), &json!([]));
    let sensex = reasons(&all, "SENSEX", "futures");
    assert_eq!(
        (&sensex[0]["code"], &sensex[0]["kind"], &sensex[0]["expiry"]),
        (
            &json!("no_lot_size"),
            &json!("index_future"),
            &json!("2026-11-26")
        )
    );
    assert_eq!(entry(&all, "SENSEX")["backtestable"], true);
}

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

fn registry_holdings(registry: &Registry, query: &Query) -> Holdings {
    let mut holdings = Holdings::default();
    for source in [INDICES_FNO, STOCKS] {
        for (date, ids) in registry.source_days(source) {
            for key in ids.iter().filter_map(|id| registry.key(*id)) {
                let held = match key {
                    Key::IndexSpot(index) => {
                        holdings.index_spots.entry(index.underlying).or_default()
                    }
                    Key::IndexFuture { index, .. } => {
                        holdings.index_futures.entry(index.underlying).or_default()
                    }
                    Key::Stock { symbol } => holdings.equities.entry(symbol.clone()).or_default(),
                    Key::StockFuture { symbol, .. } => {
                        holdings.stock_futures.entry(symbol.clone()).or_default()
                    }
                    Key::IndiaVix | Key::IndexOption { .. } | Key::StockOption { .. } => continue,
                };
                if query.holds(date) {
                    held.days.insert(date);
                    held.expiries.extend(key.expiry());
                }
            }
        }
    }
    holdings
}

#[test]
fn the_matrix_days_hold_what_the_registry_held_over_each_range() {
    let archive = three_roots();
    let (folder, _) = registered(archive.path());
    let registry = read_log(&std::fs::read(folder.path().join(LOG_FILE)).unwrap()).registry;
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
        assert_eq!(held, registry_holdings(&registry, &query), "{query:?}");
    }
    let held = holdings(&matrix, &september);
    assert!(!held.stocks().is_empty());
    assert!(held.equities.values().all(|one| one.days.is_empty()));
    let all = holdings(&matrix, &Query::default());
    assert!(
        all.stock_futures
            .values()
            .any(|one| !one.expiries.is_empty())
    );
}
