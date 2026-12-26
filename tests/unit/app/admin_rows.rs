use super::*;
use time::macros::{date, time};

fn written(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("admin-rows.json");
    std::fs::write(&path, text).unwrap();
    (folder, path)
}

const EVERY_TABLE: &str = r#"{
  "market_sessions": [
    {"id": 1, "exchange": "NSE", "segment": "fo", "open": "09:15:00", "close": "15:30:00",
     "expiring_index_close": null, "effective_from": "2024-10-01", "verified": false,
     "source": "a circular", "note": "the reference §8"},
    {"id": 2, "exchange": "BSE", "segment": "cm", "open": "09:15:00", "close": "15:45:00",
     "expiring_index_close": "15:30:00", "effective_from": "2026-12-07", "verified": true}],
  "risk_free_rates": [
    {"id": 7, "effective_from": "2026-06-06", "rate_ppb": 55000000, "entered_by": null}],
  "lot_sizes": [
    {"id": 3, "underlying": "M&M", "instrument_kind": "stock_future", "lot_size": 200,
     "first_expiry": "2026-01-06", "verified": true}],
  "charge_rates": [
    {"id": 9, "exchange": "BSE", "instrument_kind": "index_option", "component": "gst",
     "side": "both", "basis": "charges", "rate_ppb": 180000000,
     "applies_to": ["brokerage", "exchange_txn", "sebi_fee"], "effective_from": "2024-10-01"}],
  "exchange_holidays": [{"id": 4, "date": "2025-02-26", "exchange": "NSE"}],
  "full_weekend_sessions": [{"id": 5, "date": "2025-02-01", "exchange": "NSE"}],
  "market_events": [
    {"id": 6, "date": "2025-02-01", "kind": "budget", "description": "the Union budget",
     "source": "a circular", "underlying": null},
    {"id": 8, "date": "2025-04-17", "kind": "results", "underlying": "INFY"}]
}"#;

#[test]
fn an_admin_rows_file_gives_each_table_s_rows_by_their_column_names() {
    let (_folder, path) = written(EVERY_TABLE);
    let rows = read_admin_rows(&path).unwrap();
    assert_eq!(
        rows.sessions,
        [
            SessionRow {
                id: 1,
                exchange: Exchange::Nse,
                segment: Segment::Fo,
                open: time!(09:15),
                close: time!(15:30),
                expiring_index_close: None,
                effective_from: date!(2024 - 10 - 01),
                verified: false,
                on_date: None,
            },
            SessionRow {
                id: 2,
                exchange: Exchange::Bse,
                segment: Segment::Cm,
                open: time!(09:15),
                close: time!(15:45),
                expiring_index_close: Some(time!(15:30)),
                effective_from: date!(2026 - 12 - 07),
                verified: true,
                on_date: None,
            },
        ]
    );
    assert_eq!(
        rows.rates,
        [RiskFreeRateRow {
            id: 7,
            effective_from: date!(2026 - 06 - 06),
            rate_ppb: 55_000_000,
        }]
    );
    assert_eq!(
        rows.lot_sizes,
        [LotSizeRow {
            id: 3,
            underlying: "M&M".to_string(),
            instrument_kind: InstrumentKind::StockFuture,
            lot_size: 200,
            first_expiry: date!(2026 - 01 - 06),
            verified: true,
        }]
    );
    assert_eq!(
        rows.charges,
        [ChargeRow {
            id: 9,
            exchange: Exchange::Bse,
            instrument_kind: InstrumentKind::IndexOption,
            component: ChargeComponent::Gst,
            side: ChargeSide::Both,
            basis: ChargeBasis::Charges,
            rate_ppb: 180_000_000,
            applies_to: Some(vec![ChargeComponent::ExchangeTxn, ChargeComponent::SebiFee]),
            effective_from: date!(2024 - 10 - 01),
            verified: false,
        }]
    );
    assert_eq!(
        rows.holidays,
        [
            HolidayRow {
                date: date!(2025 - 02 - 26),
                exchange: Exchange::Nse,
                kind: DayKind::Holiday,
            },
            HolidayRow {
                date: date!(2025 - 02 - 01),
                exchange: Exchange::Nse,
                kind: DayKind::FullSession,
            },
        ]
    );
    assert_eq!(
        rows.market_events().unwrap(),
        [
            MarketEvent {
                date: date!(2025 - 02 - 01),
                kind: "budget".to_string(),
                underlying: None,
            },
            MarketEvent {
                date: date!(2025 - 04 - 17),
                kind: "results".to_string(),
                underlying: Some("INFY".to_string()),
            },
        ]
    );
}

#[test]
fn a_table_the_file_leaves_out_has_no_rows() {
    let (_folder, path) = written(r#"{"risk_free_rates": []}"#);
    let none = AdminRows {
        sha256: sha256_hex(br#"{"risk_free_rates": []}"#),
        ..AdminRows::default()
    };
    assert_eq!(none.market_events(), Ok(Vec::new()));
    assert_eq!(read_admin_rows(&path), Ok(none));
}

#[test]
fn a_market_event_that_cannot_be_read_refuses_only_who_asks_for_the_events() {
    let bent = r#"{"market_events": [{"id": 6, "date": "2025-02-30", "kind": "budget"}]}"#;
    let (_folder, path) = written(bent);
    let rows = read_admin_rows(&path).unwrap();
    assert_eq!(
        rows.market_events(),
        Err(
            "market_events row 6 names \"2025-02-30\", which is no date written YYYY-MM-DD"
                .to_string()
        )
    );
    let (_folder, path) = written(r#"{"market_events": 7}"#);
    let refused = read_admin_rows(&path).unwrap().market_events();
    assert!(refused.unwrap_err().contains("market_events"));
}

#[test]
fn a_row_naming_what_is_no_exchange_time_or_date_is_refused_by_its_table_and_id() {
    let refused = |text: &str| {
        let (_folder, path) = written(text);
        read_admin_rows(&path)
    };
    let error = |text: &str| Err(text.to_string());
    let session = |field: &str, value: &str| {
        let mut row = serde_json::json!({
            "id": 4, "exchange": "NSE", "segment": "fo", "open": "09:15:00",
            "close": "15:30:00", "expiring_index_close": null, "effective_from": "2024-10-01"
        });
        row[field] = serde_json::json!(value);
        refused(&serde_json::json!({ "market_sessions": [row] }).to_string())
    };
    assert_eq!(
        session("exchange", "MCX"),
        error("market_sessions row 4 names \"MCX\", which is no exchange")
    );
    assert_eq!(
        session("close", "15:30"),
        error("market_sessions row 4 names \"15:30\", which is no time written HH:MM:SS")
    );
    assert_eq!(
        session("effective_from", "2024-13-01"),
        error("market_sessions row 4 names \"2024-13-01\", which is no date written YYYY-MM-DD")
    );
    let lot = r#"{"lot_sizes": [{"id": 5, "underlying": "NIFTY", "instrument_kind": "index_swap",
                  "lot_size": 65, "first_expiry": "2026-01-06"}]}"#;
    assert_eq!(
        refused(lot),
        error("lot_sizes row 5 names \"index_swap\", which is no instrument kind")
    );
    for not_an_object in ["[]", "42", "{"] {
        let (_folder, path) = written(not_an_object);
        let read = read_admin_rows(&path);
        assert!(
            matches!(&read, Err(error) if error.contains("is not an admin rows file")),
            "{not_an_object}: {read:?}"
        );
    }
    let missing = read_admin_rows(std::path::Path::new("/nonexistent/admin-rows.json"));
    assert!(
        matches!(&missing, Err(error) if error.starts_with("could not read")),
        "{missing:?}"
    );
}
