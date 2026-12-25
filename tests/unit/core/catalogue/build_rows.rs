use super::tests::{built, charge, charges, entry, fixture, lot, lots, option_codes, sessions};
use super::*;
use crate::scan::{ScanKind, ScanRecord, ScanState};
use crate::tables::{ChargeComponent, ChargeSide};
use serde_json::json;
use time::macros::date;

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
    let later = charge(
        Exchange::Bse,
        ChargeComponent::Stt,
        ChargeSide::Sell,
        date!(2026 - 11 - 01),
    );
    late_stt.extend([later.clone(), later]);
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
    let nifty = &entry(&unlotted, "NIFTY")["instruments"][1];
    assert_eq!(nifty["reasons"], json!([]));
    assert_eq!(
        nifty["stand_ins"],
        json!({ "lot_sizes": [{
            "row": 0, "underlying": "NIFTY", "instrument_kind": "index_option",
            "lot_size": 65, "row_lot_size": 65, "first_expiry": "2026-09-02",
            "from": "2026-09-01", "to": "2026-09-01"
        }] })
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
        date!(2026 - 10 - 01),
    ));
    let first_day = built(
        &fixture,
        &lots(),
        &late_nse_stt,
        &sessions(),
        Query::default(),
    );
    let stt = &entry(&first_day, "NIFTY")["instruments"][1];
    assert_eq!(
        (&stt["reasons"], &stt["backtestable"]),
        (&json!([]), &json!(true))
    );
    let stood = &stt["stand_ins"]["charges"][0];
    assert_eq!(
        [
            &stood["component"],
            &stood["side"],
            &stood["effective_from"]
        ],
        [&json!("stt"), &json!("sell"), &json!("2026-10-01")]
    );
    assert_eq!(
        [&stood["from"], &stood["to"]],
        [&json!("2026-09-01"), &json!("2026-09-01")]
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
