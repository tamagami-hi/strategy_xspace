use super::*;
use crate::costs::support::seed_rows::stock_seed_rows;
use crate::tables::ChargeBasis;
use time::macros::date;

const TODAY: Date = date!(2026 - 10 - 29);
const LATER: Date = date!(2027 - 01 - 01);
const KINDS: [(&str, InstrumentKind); 2] = [
    ("futures", InstrumentKind::StockFuture),
    ("options", InstrumentKind::StockOption),
];

fn each(check: impl Fn(&'static str, Exchange, InstrumentKind)) {
    for (instrument, kind) in KINDS {
        for exchange in [Exchange::Nse, Exchange::Bse] {
            check(instrument, exchange, kind);
        }
    }
}

fn messages(charges: &[ChargeRow], exchange: Exchange, kind: InstrumentKind) -> Vec<String> {
    let reasons = no_charge_rates("futures", charges, exchange, kind, TODAY);
    reasons.into_iter().map(|reason| reason.message).collect()
}

fn stamp_from_later(settles: bool) -> Vec<ChargeRow> {
    let moved = |row: &ChargeRow| {
        row.component == ChargeComponent::StampDuty
            && (row.basis == ChargeBasis::SettlementValue) == settles
    };
    let mut rows = stock_seed_rows();
    for row in rows.iter_mut().filter(|row| moved(row)) {
        row.effective_from = LATER;
    }
    rows
}

#[test]
fn the_seeded_stock_rows_are_every_one_the_seed_files_hold() {
    let rows = stock_seed_rows();
    let of = |kind, settles| {
        let held = rows.iter().filter(|row| row.instrument_kind == kind);
        held.filter(|row| (row.basis == ChargeBasis::SettlementValue) == settles)
            .count()
    };
    assert_eq!(
        KINDS.map(|(_, kind)| (of(kind, false), of(kind, true))),
        [(15, 4), (15, 4)]
    );
}

#[test]
fn a_settlement_rate_beside_a_trading_rate_of_one_date_is_no_tie() {
    let rows = stock_seed_rows();
    each(|instrument, exchange, kind| {
        for date in [date!(2024 - 10 - 01), TODAY] {
            let reasons = no_charge_rates(instrument, &rows, exchange, kind, date);
            assert!(reasons.is_empty(), "{exchange:?} {kind:?} {reasons:?}");
        }
    });
}

#[test]
fn a_trading_rate_not_yet_in_force_is_refused_beside_a_settlement_rate_that_is() {
    let rows = stamp_from_later(false);
    each(|_, exchange, kind| {
        let (exchange_name, kind_name) = (exchange.name(), kind.name());
        assert_eq!(
            messages(&rows, exchange, kind),
            [format!(
                "no stamp_duty rate for buy on {exchange_name} {kind_name} is in force on {TODAY}"
            )]
        );
    });
}

#[test]
fn a_settlement_rate_not_yet_in_force_is_refused_beside_a_trading_rate_that_is() {
    let rows = stamp_from_later(true);
    each(|_, exchange, kind| {
        let (exchange_name, kind_name) = (exchange.name(), kind.name());
        assert_eq!(
            messages(&rows, exchange, kind),
            [format!(
                "no stamp_duty settlement rate for buy on {exchange_name} {kind_name} is in force on {TODAY}"
            )]
        );
    });
}

#[test]
fn settlement_rates_alone_are_no_rates_to_trade_on() {
    let mut rows = stock_seed_rows();
    rows.retain(|row| row.basis == ChargeBasis::SettlementValue);
    each(|_, exchange, kind| {
        assert_eq!(
            messages(&rows, exchange, kind),
            [format!(
                "{} has no {} charge rates",
                exchange.name(),
                kind.name()
            )]
        );
    });
}

#[test]
fn two_trading_rates_of_one_date_are_still_a_tie_whatever_turnover_they_name() {
    let mut rows = stock_seed_rows();
    let twin = rows.iter().find(|row| {
        row.component == ChargeComponent::StampDuty && row.basis == ChargeBasis::Turnover
    });
    let twin = ChargeRow {
        basis: ChargeBasis::PremiumTurnover,
        ..twin.unwrap().clone()
    };
    let (exchange, kind) = (twin.exchange, twin.instrument_kind);
    rows.push(twin);
    assert_eq!(messages(&rows, exchange, kind).len(), 1);
}
