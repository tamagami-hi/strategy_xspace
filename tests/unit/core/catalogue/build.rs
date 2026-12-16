use super::*;
use crate::archive::support::write_day_file;
use crate::calendar::days::index_days;
use crate::registry::support::{ARCHIVE_FILES, archive_copy};
use crate::scan::support::scanned;
use crate::scan::{ScanKind, ScanRecord, ScanState};
use crate::tables::{ChargeBasis, ChargeComponent, ChargeSide};
use serde_json::{Value, json};
use time::macros::{date, time};

const AS_OF: u64 = 1_793_257_200_000;

struct Fixture {
    archive: tempfile::TempDir,
    days: Vec<IndexDay>,
    scans: ScanIndex,
    matrix: MatrixDays,
}

fn fixture() -> Fixture {
    let mut files = ARCHIVE_FILES.to_vec();
    files.push("sensex/INDICES/SENSEX/2026-10-29.bin.zst");
    let archive = archive_copy(&files);
    for date in ["2026-10-28", "2026-10-29"] {
        write_day_file(archive.path(), "NIFTYNXT50", date, "2026-10-29", &[]);
    }
    let (scans, matrix) = scanned(archive.path());
    let days = index_days(archive.path()).unwrap();
    Fixture {
        archive,
        days,
        scans,
        matrix,
    }
}

fn lot(underlying: &str, size: i32, first_expiry: Date) -> LotSizeRow {
    LotSizeRow {
        id: 0,
        underlying: underlying.to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        lot_size: size,
        first_expiry,
        verified: false,
    }
}

fn lots() -> Vec<LotSizeRow> {
    vec![
        lot("NIFTY", 75, date!(2025 - 01 - 02)),
        lot("NIFTY", 65, date!(2026 - 01 - 06)),
        lot("BANKNIFTY", 30, date!(2026 - 01 - 27)),
        lot("SENSEX", 20, date!(2025 - 01 - 07)),
    ]
}

fn charge(
    exchange: Exchange,
    component: ChargeComponent,
    side: ChargeSide,
    from: Date,
) -> ChargeRow {
    ChargeRow {
        id: 0,
        exchange,
        instrument_kind: InstrumentKind::IndexOption,
        component,
        side,
        basis: ChargeBasis::PremiumTurnover,
        rate_ppb: 1_000,
        applies_to: None,
        effective_from: from,
        verified: false,
    }
}

fn charges() -> Vec<ChargeRow> {
    use ChargeComponent::{ExchangeTxn, Gst, Ipft, SebiFee, StampDuty, Stt};
    use ChargeSide::{Both, Buy, Sell};
    let since = date!(2024 - 10 - 01);
    let mut rows = Vec::new();
    for exchange in Exchange::ALL {
        for (component, side) in [
            (Stt, Sell),
            (ExchangeTxn, Both),
            (SebiFee, Both),
            (StampDuty, Buy),
            (Gst, Both),
        ] {
            rows.push(charge(exchange, component, side, since));
        }
    }
    rows.push(charge(Exchange::Nse, Ipft, Both, since));
    rows
}

fn sessions() -> Vec<SessionRow> {
    Exchange::ALL
        .map(|exchange| SessionRow {
            id: 0,
            exchange,
            segment: Segment::Fo,
            open: time!(09:15),
            close: time!(15:40),
            expiring_index_close: None,
            effective_from: date!(2024 - 10 - 01),
            verified: false,
            on_date: None,
        })
        .to_vec()
}

fn built(
    fixture: &Fixture,
    lot_sizes: &[LotSizeRow],
    charges: &[ChargeRow],
    sessions: &[SessionRow],
    query: Query,
) -> Value {
    let inputs = Inputs {
        days: &fixture.days,
        scans: &fixture.scans,
        matrix: &fixture.matrix,
        lot_sizes,
        charges,
        sessions,
    };
    serde_json::to_value(build_catalogue(&inputs, &query, AS_OF)).unwrap()
}

fn entry<'a>(catalogue: &'a Value, name: &str) -> &'a Value {
    catalogue["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["name"] == name)
        .unwrap()
}

fn option_codes(catalogue: &Value, name: &str) -> Vec<String> {
    entry(catalogue, name)["instruments"][1]["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|reason| reason["code"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn with_every_row_present_each_classified_chain_is_backtestable_and_india_vix_is_not() {
    let fixture = fixture();
    let all = built(&fixture, &lots(), &charges(), &sessions(), Query::default());
    assert_eq!(
        (
            &all["as_of_ts"],
            &all["range"],
            &all["include_untrusted_days"]
        ),
        (&json!(AS_OF), &Value::Null, &json!(false))
    );
    let names: Vec<&str> = all["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["BANKNIFTY", "INDIAVIX", "NIFTY", "NIFTYNXT50", "SENSEX"]
    );
    for name in ["BANKNIFTY", "NIFTY", "SENSEX"] {
        assert_eq!(option_codes(&all, name), Vec::<String>::new(), "{name}");
        assert_eq!(entry(&all, name)["backtestable"], true, "{name}");
    }
    let nifty = entry(&all, "NIFTY");
    assert_eq!(
        (&nifty["exchange"], &nifty["derivatives_segment"]),
        (&json!("NSE"), &json!("NFO"))
    );
    assert_eq!(nifty["untrusted_days"], json!(["2026-08-27", "2026-08-31"]));
    assert_eq!(nifty["unscanned_days"], json!([]));
    assert_eq!(
        nifty["instruments"],
        json!([
            {"instrument": "spot", "source": "INDICES/NIFTY", "canonical": true,
             "first_date": "2026-08-27", "last_date": "2026-10-29", "days": 4},
            {"instrument": "options", "source": "INDICES/NIFTY",
             "first_date": "2026-08-27", "last_date": "2026-10-29", "days": 4, "trusted_days": 2,
             "backtestable": true, "reasons": []}
        ])
    );
    let sensex = entry(&all, "SENSEX");
    assert_eq!(
        (&sensex["exchange"], &sensex["derivatives_segment"]),
        (&json!("BSE"), &json!("BFO"))
    );
    let vix = entry(&all, "INDIAVIX");
    assert_eq!(
        vix,
        &json!({
            "name": "INDIAVIX", "kind": "index", "exchange": "NSE", "derivatives_segment": "NFO",
            "instruments": [
                {"instrument": "spot", "source": "INDICES/NIFTY", "canonical": true,
                 "first_date": "2026-08-27", "last_date": "2026-10-29", "days": 4}],
            "untrusted_days": [], "unscanned_days": [],
            "backtestable": false,
            "reasons": [{"code": "no_tradable_instrument", "instrument": null,
                         "message": "INDIAVIX has no option, future or equity in the archive"}],
            "sources": ["seconds"], "minute_instruments": []
        })
    );
}

#[test]
fn an_unclassified_index_is_listed_with_its_days_and_the_reason_unclassified() {
    let fixture = fixture();
    let all = built(&fixture, &lots(), &charges(), &sessions(), Query::default());
    let message = "NIFTYNXT50 is in the archive, but no exchange is classified for it";
    assert_eq!(
        entry(&all, "NIFTYNXT50"),
        &json!({
            "name": "NIFTYNXT50", "kind": "index", "exchange": null, "derivatives_segment": null,
            "instruments": [
                {"instrument": "spot", "source": "INDICES/NIFTYNXT50", "canonical": true,
                 "first_date": "2026-10-28", "last_date": "2026-10-29", "days": 2},
                {"instrument": "options", "source": "INDICES/NIFTYNXT50",
                 "first_date": "2026-10-28", "last_date": "2026-10-29", "days": 2, "trusted_days": 2,
                 "backtestable": false,
                 "reasons": [{"code": "unclassified", "instrument": "options", "message": message}]}],
            "untrusted_days": [], "unscanned_days": ["2026-10-28", "2026-10-29"],
            "backtestable": false,
            "reasons": [{"code": "unclassified", "instrument": null, "message": message}],
            "sources": ["seconds"], "minute_instruments": []
        })
    );
}

#[test]
fn a_range_with_no_day_or_no_trusted_day_says_so_with_its_dates() {
    let fixture = fixture();
    let query = |from, to, include| Query {
        from: Some(from),
        to: Some(to),
        include_untrusted_days: include,
    };
    let empty = built(
        &fixture,
        &lots(),
        &charges(),
        &sessions(),
        query(date!(2026 - 08 - 28), date!(2026 - 08 - 30), false),
    );
    assert_eq!(
        empty["range"],
        json!({"from": "2026-08-28", "to": "2026-08-30"})
    );
    assert_eq!(
        entry(&empty, "NIFTY")["instruments"][1]["reasons"],
        json!([{"code": "no_days", "instrument": "options", "from": "2026-08-28", "to": "2026-08-30",
                "message": "the archive holds no options day of NIFTY from 2026-08-28 to 2026-08-30"}])
    );
    assert_eq!(
        entry(&empty, "NIFTY")["instruments"][0]["first_date"],
        Value::Null
    );
    let schema_1 = built(
        &fixture,
        &lots(),
        &charges(),
        &sessions(),
        query(date!(2026 - 08 - 27), date!(2026 - 08 - 31), false),
    );
    assert_eq!(
        entry(&schema_1, "NIFTY")["instruments"][1]["reasons"],
        json!([{"code": "no_trusted_days", "instrument": "options", "from": "2026-08-27", "to": "2026-08-31",
                "message": "every options day of NIFTY from 2026-08-27 to 2026-08-31 has an untrusted strike axis (row 28)"}])
    );
    let included = built(
        &fixture,
        &lots(),
        &charges(),
        &sessions(),
        query(date!(2026 - 08 - 27), date!(2026 - 08 - 31), true),
    );
    assert_eq!(option_codes(&included, "NIFTY"), Vec::<String>::new());
    assert_eq!(
        entry(&included, "NIFTY")["untrusted_days"],
        json!(["2026-08-27", "2026-08-31"])
    );
}

#[test]
fn a_missing_lot_size_charge_or_session_is_named_in_the_table_s_order() {
    let fixture = fixture();
    let no_sensex_lot: Vec<LotSizeRow> = lots()
        .into_iter()
        .filter(|row| row.underlying != "SENSEX")
        .collect();
    let mut late_stt = charges();
    late_stt
        .retain(|row| !(row.exchange == Exchange::Bse && row.component == ChargeComponent::Stt));
    late_stt.push(charge(
        Exchange::Bse,
        ChargeComponent::Stt,
        ChargeSide::Sell,
        date!(2026 - 11 - 01),
    ));
    let nse_only: Vec<SessionRow> = sessions()
        .into_iter()
        .filter(|row| row.exchange == Exchange::Nse)
        .collect();
    let all = built(
        &fixture,
        &no_sensex_lot,
        &late_stt,
        &nse_only,
        Query::default(),
    );
    assert_eq!(
        entry(&all, "SENSEX")["instruments"][1]["reasons"],
        json!([
            {"code": "no_lot_size", "instrument": "options", "kind": "index_option", "expiry": "2026-10-29",
             "message": "no index_option lot size of SENSEX applies to the contract expiring on 2026-10-29"},
            {"code": "no_charge_rate", "instrument": "options", "exchange": "BSE", "kind": "index_option",
             "component": "stt", "side": "sell", "date": "2026-10-29",
             "message": "no stt rate for sell on BSE index_option is in force on 2026-10-29"},
            {"code": "no_session", "instrument": "options", "exchange": "BSE", "segment": "fo", "date": "2026-10-29",
             "message": "no BSE fo session is in force on 2026-10-29"}
        ])
    );
    assert_eq!(entry(&all, "SENSEX")["backtestable"], false);
    assert_eq!(option_codes(&all, "NIFTY"), Vec::<String>::new());
    let late_lot = vec![lot("NIFTY", 65, date!(2026 - 09 - 02))];
    let unlotted = built(
        &fixture,
        &late_lot,
        &charges(),
        &sessions(),
        Query::default(),
    );
    let nifty = &entry(&unlotted, "NIFTY")["instruments"][1]["reasons"][0];
    assert_eq!(
        (&nifty["code"], &nifty["expiry"]),
        (&json!("no_lot_size"), &json!("2026-09-01"))
    );
    let october = Query {
        from: Some(date!(2026 - 10 - 29)),
        to: Some(date!(2026 - 10 - 29)),
        include_untrusted_days: false,
    };
    let by_expiry = vec![lot("NIFTY", 65, date!(2026 - 11 - 01))];
    let kept_lot = built(&fixture, &by_expiry, &charges(), &sessions(), october);
    assert_eq!(option_codes(&kept_lot, "NIFTY"), Vec::<String>::new());
    let mut late_nse_stt = charges();
    late_nse_stt
        .retain(|row| !(row.exchange == Exchange::Nse && row.component == ChargeComponent::Stt));
    late_nse_stt.push(charge(
        Exchange::Nse,
        ChargeComponent::Stt,
        ChargeSide::Sell,
        date!(2026 - 09 - 01),
    ));
    let first_day = built(
        &fixture,
        &lots(),
        &late_nse_stt,
        &sessions(),
        Query::default(),
    );
    let stt = &entry(&first_day, "NIFTY")["instruments"][1]["reasons"][0];
    assert_eq!(
        (&stt["code"], &stt["date"]),
        (&json!("no_charge_rate"), &json!("2026-08-27"))
    );
}

fn record(date: Date, source: &str, state: ScanState) -> ScanRecord {
    let kind = ScanKind::ArchiveChain;
    ScanRecord::unread(date, source.to_string(), kind, state)
}

#[test]
fn the_days_without_an_accepted_record_are_listed() {
    let mut fixture = fixture();
    fixture.scans = ScanIndex::default();
    let all = built(&fixture, &lots(), &charges(), &sessions(), Query::default());
    assert_eq!(
        entry(&all, "BANKNIFTY")["unscanned_days"],
        json!(["2026-09-01"])
    );
    assert_eq!(
        entry(&all, "NIFTY")["unscanned_days"],
        json!(["2026-08-27", "2026-08-31", "2026-09-01", "2026-10-29"])
    );
    let nifty = "INDICES/NIFTY";
    fixture
        .scans
        .insert(&record(date!(2026 - 08 - 27), nifty, ScanState::Accepted));
    fixture
        .scans
        .insert(&record(date!(2026 - 08 - 31), nifty, ScanState::Refused));
    fixture
        .scans
        .insert(&record(date!(2026 - 09 - 01), nifty, ScanState::LeftOut));
    let bank = record(
        date!(2026 - 09 - 01),
        "INDICES/BANKNIFTY",
        ScanState::Accepted,
    );
    fixture.scans.insert(&bank);
    let all = built(&fixture, &lots(), &charges(), &sessions(), Query::default());
    assert_eq!(entry(&all, "BANKNIFTY")["unscanned_days"], json!([]));
    assert_eq!(
        entry(&all, "NIFTY")["unscanned_days"],
        json!(["2026-08-31", "2026-09-01", "2026-10-29"])
    );
    assert!(fixture.archive.path().join("INDICES/NIFTYNXT50").is_dir());
}
