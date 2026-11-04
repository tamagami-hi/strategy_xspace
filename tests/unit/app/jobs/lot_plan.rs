use super::*;
use crate::jobs::lot_master::Contract;
use std::collections::BTreeMap;
use time::macros::date;

const FILE_DATE: Date = date!(2026 - 11 - 04);

fn row(id: i64, kind: InstrumentKind, underlying: &str, lot: i32, from: Date) -> LotSizeRow {
    LotSizeRow {
        id,
        underlying: underlying.to_string(),
        instrument_kind: kind,
        lot_size: lot,
        first_expiry: from,
        verified: false,
    }
}

fn master(contracts: &[(InstrumentKind, &str, Date, i32)], equities: &[(&str, i32)]) -> Master {
    Master {
        contracts: contracts
            .iter()
            .map(|(kind, underlying, expiry, lot)| {
                let contract = Contract {
                    kind: *kind,
                    underlying: underlying.to_string(),
                    expiry: *expiry,
                };
                (contract, *lot)
            })
            .collect::<BTreeMap<_, _>>(),
        equities: equities
            .iter()
            .map(|(stock, lot)| (stock.to_string(), *lot))
            .collect(),
    }
}

fn add(kind: InstrumentKind, underlying: &str, lot_size: i32, first_expiry: Date) -> Change {
    Change::Add {
        underlying: underlying.to_string(),
        kind,
        lot_size,
        first_expiry,
    }
}

#[test]
fn a_contract_that_agrees_with_the_row_in_force_adds_nothing() {
    let rows = [row(
        1,
        InstrumentKind::IndexOption,
        "NIFTY",
        65,
        date!(2026 - 01 - 06),
    )];
    let file = master(
        &[(
            InstrumentKind::IndexOption,
            "NIFTY",
            date!(2026 - 11 - 24),
            65,
        )],
        &[],
    );
    let plan = planned(&rows, &file, FILE_DATE);
    assert_eq!((plan.changes, plan.unchanged), (Vec::new(), 1));
}

#[test]
fn a_lot_that_differs_adds_one_row_from_that_contract_and_later_contracts_follow_it() {
    let rows = [row(
        1,
        InstrumentKind::StockFuture,
        "TCS",
        175,
        date!(2026 - 01 - 01),
    )];
    let kind = InstrumentKind::StockFuture;
    let file = master(
        &[
            (kind, "TCS", date!(2026 - 11 - 24), 175),
            (kind, "TCS", date!(2026 - 12 - 29), 150),
            (kind, "TCS", date!(2027 - 01 - 26), 150),
        ],
        &[],
    );
    let plan = planned(&rows, &file, FILE_DATE);
    assert_eq!(plan.changes, [add(kind, "TCS", 150, date!(2026 - 12 - 29))]);
    assert_eq!(plan.unchanged, 2);
}

#[test]
fn a_lot_that_goes_back_adds_a_row_again() {
    let kind = InstrumentKind::StockFuture;
    let file = master(
        &[
            (kind, "TCS", date!(2026 - 11 - 24), 175),
            (kind, "TCS", date!(2026 - 12 - 29), 150),
            (kind, "TCS", date!(2027 - 01 - 26), 175),
        ],
        &[],
    );
    let plan = planned(&[], &file, FILE_DATE);
    assert_eq!(
        plan.changes,
        [
            add(kind, "TCS", 175, date!(2026 - 11 - 24)),
            add(kind, "TCS", 150, date!(2026 - 12 - 29)),
            add(kind, "TCS", 175, date!(2027 - 01 - 26)),
        ]
    );
}

#[test]
fn a_row_on_the_contract_s_own_expiry_that_differs_is_corrected_not_doubled() {
    let kind = InstrumentKind::IndexOption;
    let rows = [row(7, kind, "SENSEX", 25, date!(2027 - 01 - 01))];
    let file = master(&[(kind, "SENSEX", date!(2027 - 01 - 01), 20)], &[]);
    let plan = planned(&rows, &file, FILE_DATE);
    let want = Change::Correct {
        id: 7,
        lot_size: 20,
        was: 25,
    };
    assert_eq!(plan.changes, [want]);
}

#[test]
fn an_equity_row_takes_effect_on_the_file_s_date_and_only_when_its_lot_differs() {
    let kind = InstrumentKind::Equity;
    let rows = [row(1, kind, "RELIANCE", 1, date!(2026 - 10 - 01))];
    let file = master(&[], &[("RELIANCE", 1), ("TCS", 1)]);
    let plan = planned(&rows, &file, FILE_DATE);
    assert_eq!(plan.changes, [add(kind, "TCS", 1, FILE_DATE)]);
    assert_eq!(plan.unchanged, 1);
    let split = master(&[], &[("RELIANCE", 2)]);
    let plan = planned(&rows, &split, FILE_DATE);
    assert_eq!(plan.changes, [add(kind, "RELIANCE", 2, FILE_DATE)]);
}

#[test]
fn one_kind_s_row_never_answers_for_another() {
    let rows = [row(
        1,
        InstrumentKind::IndexOption,
        "NIFTY",
        65,
        date!(2026 - 01 - 06),
    )];
    let kind = InstrumentKind::IndexFuture;
    let file = master(&[(kind, "NIFTY", date!(2026 - 11 - 24), 65)], &[]);
    let plan = planned(&rows, &file, FILE_DATE);
    assert_eq!(
        plan.changes,
        [add(kind, "NIFTY", 65, date!(2026 - 11 - 24))]
    );
}
