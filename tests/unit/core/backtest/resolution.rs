use crate::archive::support::write_day_file;
use crate::backtest::input::RunError;
use crate::backtest::support::{Bench, fields, files_in, opening_at_strike, opening_second};
use crate::costs::support::seeded_charges;
use crate::exchange::Exchange;
use crate::results::daily::{DAILY_FILE, DailyRow};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use std::collections::BTreeSet;
use time::Date;
use time::macros::date;

struct Expected {
    underlying: &'static str,
    date: Date,
    strike: Option<i64>,
    keys: [&'static str; 4],
    prices: [i64; 4],
    lot: i32,
    exchange: Exchange,
    exchange_txn: [i128; 4],
    ipft: [i128; 4],
    charges: i64,
    gross: i64,
    session: i64,
}

fn expected() -> [Expected; 3] {
    [
        Expected {
            underlying: "NIFTY",
            date: date!(2026 - 10 - 29),
            strike: None,
            keys: [
                "OPT:NFO:NIFTY:2026-11-03:2455000:CE",
                "OPT:NFO:NIFTY:2026-11-03:2455000:PE",
                "OPT:NFO:NIFTY:2026-11-03:2455000:CE",
                "OPT:NFO:NIFTY:2026-11-03:2455000:PE",
            ],
            prices: [2_455_210, 2_455_211, 2_455_320, 2_455_321],
            lot: 65,
            exchange: Exchange::Nse,
            exchange_txn: [
                56_701_687_756_350,
                56_701_710_850_785,
                56_704_228_144_200,
                56_704_251_238_635,
            ],
            ipft: [159_588_650, 159_588_715, 159_595_800, 159_595_865],
            charges: 756_734,
            gross: -14_300,
            session: 21,
        },
        Expected {
            underlying: "BANKNIFTY",
            date: date!(2026 - 09 - 01),
            strike: Some(5_470_000),
            keys: [
                "OPT:NFO:BANKNIFTY:2026-09-29:5470000:CE",
                "OPT:NFO:BANKNIFTY:2026-09-29:5470000:PE",
                "OPT:NFO:BANKNIFTY:2026-09-29:5470000:CE",
                "OPT:NFO:BANKNIFTY:2026-09-29:5470000:PE",
            ],
            prices: [5_470_210, 5_470_211, 5_470_320, 5_470_321],
            lot: 30,
            exchange: Exchange::Nse,
            exchange_txn: [
                58_306_804_283_700,
                58_306_814_942_670,
                58_307_976_770_400,
                58_307_987_429_370,
            ],
            ipft: [164_106_300, 164_106_330, 164_109_600, 164_109_630],
            charges: 778_152,
            gross: -6_600,
            session: 21,
        },
        Expected {
            underlying: "SENSEX",
            date: date!(2026 - 10 - 29),
            strike: None,
            keys: [
                "OPT:BFO:SENSEX:2026-10-29:8200000:CE",
                "OPT:BFO:SENSEX:2026-10-29:8200000:PE",
                "OPT:BFO:SENSEX:2026-10-29:8200000:CE",
                "OPT:BFO:SENSEX:2026-10-29:8200000:PE",
            ],
            prices: [8_200_210, 8_200_211, 8_200_320, 8_200_321],
            lot: 20,
            exchange: Exchange::Bse,
            exchange_txn: [
                53_301_365_000_000,
                53_301_371_500_000,
                53_302_080_000_000,
                53_302_086_500_000,
            ],
            ipft: [0, 0, 0, 0],
            charges: 754_212,
            gross: -4_400,
            session: 22,
        },
    ]
}

fn opening_at(underlying: &str, strike: Option<i64>) -> Document {
    match strike {
        Some(strike) => opening_at_strike(underlying, strike),
        None => opening_second(underlying),
    }
}

#[test]
fn one_document_over_each_underlying_reads_its_own_chain_keys_lot_charges_and_session() {
    let bench = Bench::archive();
    for want in expected() {
        let (folder, summary) = bench.run(
            &opening_at(want.underlying, want.strike),
            fields(want.date, want.date),
        );
        let summary = summary.unwrap();
        let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
        let keys: Vec<String> = fills.iter().map(|fill| fill.key.to_string()).collect();
        assert_eq!(keys, want.keys, "{}", want.underlying);
        let sides: Vec<Side> = fills.iter().map(|fill| fill.side).collect();
        assert_eq!(sides, [Side::Sell, Side::Sell, Side::Buy, Side::Buy]);
        let prices: Vec<i64> = fills.iter().map(|fill| fill.fill_price).collect();
        assert_eq!(prices, want.prices, "{}", want.underlying);
        assert!(
            fills
                .iter()
                .all(|fill| (fill.lot_size, fill.quantity) == (want.lot, i64::from(want.lot)))
        );
        let txn: Vec<Option<i128>> = fills.iter().map(|fill| fill.charges.exchange_txn).collect();
        assert_eq!(txn, want.exchange_txn.map(Some), "{}", want.underlying);
        let ipft: Vec<Option<i128>> = fills.iter().map(|fill| fill.charges.ipft).collect();
        assert_eq!(ipft, want.ipft.map(Some), "{}", want.underlying);
        let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
        assert_eq!(
            (days[0].gross_pnl, days[0].charges, days[0].net_pnl),
            (
                Some(want.gross),
                Some(want.charges),
                Some(want.gross - want.charges)
            ),
            "{}",
            want.underlying
        );
        assert_eq!(
            summary.rows.sessions,
            BTreeSet::from([want.session]),
            "{}",
            want.underlying
        );
        let exchanges: BTreeSet<Exchange> = summary
            .rows
            .charges
            .iter()
            .map(|id| seeded_charges()[*id as usize - 1].exchange)
            .collect();
        assert_eq!(
            exchanges,
            BTreeSet::from([want.exchange]),
            "{}",
            want.underlying
        );
        let lots: BTreeSet<i32> = summary
            .rows
            .lot_sizes
            .iter()
            .map(|id| bench.lot_sizes[*id as usize - 1].lot_size)
            .collect();
        assert_eq!(lots, BTreeSet::from([want.lot]), "{}", want.underlying);
    }
}

#[test]
fn sensex_s_atm_call_and_put_are_their_bfo_keys() {
    let bench = Bench::archive();
    let (folder, _) = bench.run(
        &opening_second("SENSEX"),
        fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29)),
    );
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let keys: Vec<String> = fills.iter().map(|fill| fill.key.to_string()).collect();
    let (call, put) = (
        "OPT:BFO:SENSEX:2026-10-29:8200000:CE",
        "OPT:BFO:SENSEX:2026-10-29:8200000:PE",
    );
    assert_eq!(keys, [call, put, call, put]);
}

#[test]
fn a_name_the_catalogue_lacks_is_e_underlying_and_one_it_cannot_back_is_not_backtestable() {
    let bench = Bench::archive();
    write_day_file(
        &bench.archive,
        "NIFTYNXT50",
        "2026-10-29",
        "2026-10-29",
        &[],
    );
    let day = fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29));
    let (folder, result) = bench.run(&opening_second("NIFTYX"), day);
    let Err(RunError::Invalid(issues)) = result else {
        panic!("the run was not refused: {result:?}");
    };
    let found: Vec<(&str, &str)> = issues.iter().map(|i| (i.code, i.path.as_str())).collect();
    assert_eq!(found, [("E_UNDERLYING", "/underlying/name")]);
    assert_eq!(files_in(folder.path()), Vec::<String>::new());
    let (folder, result) = bench.run(&opening_second("NIFTYNXT50"), day);
    let Err(RunError::NotBacktestable(reasons)) = result else {
        panic!("the run was not refused: {result:?}");
    };
    let codes: Vec<(&str, Option<&str>)> = reasons.iter().map(|r| (r.code, r.instrument)).collect();
    assert_eq!(codes, [("unclassified", Some("options"))]);
    assert_eq!(files_in(folder.path()), Vec::<String>::new());
}

#[test]
fn an_atm_leg_on_a_day_whose_spot_is_off_the_axis_enters_nothing_and_names_why() {
    let bench = Bench::archive();
    let day = fields(date!(2026 - 09 - 01), date!(2026 - 09 - 01));
    let (folder, summary) = bench.run(&opening_at("BANKNIFTY", None), day);
    assert_eq!(summary.unwrap().days_traded, 0);
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    assert!(fills.is_empty());
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let named: Vec<(&str, Option<u16>, &str)> = events
        .iter()
        .filter(|event| event.kind != "order")
        .map(|event| (event.kind.as_str(), event.leg, event.detail.as_str()))
        .collect();
    assert_eq!(
        named,
        [
            ("unresolved_leg", Some(0), r#"{"reason":"atm_off_axis"}"#),
            ("unresolved_leg", Some(1), r#"{"reason":"atm_off_axis"}"#),
            ("skip_day", None, "{}"),
        ]
    );
}
