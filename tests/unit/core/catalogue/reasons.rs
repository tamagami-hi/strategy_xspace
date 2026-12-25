use super::*;
use crate::costs::support::seed_rows::stock_seed_rows;
use crate::tables::{ChargeBasis, ChargeComponent};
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

fn judged(rows: &[ChargeRow], exchange: Exchange, kind: InstrumentKind) -> Judged {
    charges(
        "futures",
        rows,
        (exchange, kind),
        TODAY,
        [TODAY].into_iter(),
    )
}

fn messages(rows: &[ChargeRow], exchange: Exchange, kind: InstrumentKind) -> Vec<String> {
    let reasons = judged(rows, exchange, kind).reasons;
    reasons.into_iter().map(|reason| reason.message).collect()
}

fn stood_in(rows: &[ChargeRow], exchange: Exchange, kind: InstrumentKind) -> Vec<String> {
    let judged = judged(rows, exchange, kind);
    assert_eq!(judged.reasons, []);
    let each = judged.charges.iter().map(|charge| {
        let (component, basis) = (charge.component.name(), charge.basis.name());
        assert_eq!((charge.exchange, charge.instrument_kind), (exchange, kind));
        assert_eq!((charge.from, charge.to), (TODAY, TODAY));
        format!("{component} {basis} from {}", charge.effective_from)
    });
    each.collect()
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
            let judged = charges(
                instrument,
                &rows,
                (exchange, kind),
                date,
                [date].into_iter(),
            );
            assert!(judged.on_own_rows(), "{exchange:?} {kind:?} {judged:?}");
        }
    });
}

#[test]
fn a_trading_rate_not_yet_in_force_is_stood_in_beside_a_settlement_rate_that_is() {
    let rows = stamp_from_later(false);
    each(|_, exchange, kind| {
        let basis = match kind {
            InstrumentKind::StockOption => "premium_turnover",
            _ => "turnover",
        };
        assert_eq!(
            stood_in(&rows, exchange, kind),
            [format!("stamp_duty {basis} from {LATER}")]
        );
    });
}

#[test]
fn a_settlement_rate_not_yet_in_force_is_stood_in_beside_a_trading_rate_that_is() {
    let rows = stamp_from_later(true);
    each(|_, exchange, kind| {
        assert_eq!(
            stood_in(&rows, exchange, kind),
            [format!("stamp_duty settlement_value from {LATER}")]
        );
    });
}

#[test]
fn two_first_rates_of_one_later_date_are_refused_and_name_which_of_the_two_kinds() {
    for (settles, named) in [(false, ""), (true, " settlement")] {
        let mut rows = stamp_from_later(settles);
        let twins: Vec<ChargeRow> = rows
            .iter()
            .filter(|row| row.effective_from == LATER)
            .cloned()
            .collect();
        rows.extend(twins);
        each(|_, exchange, kind| {
            let (exchange_name, kind_name) = (exchange.name(), kind.name());
            assert_eq!(
                messages(&rows, exchange, kind),
                [format!(
                    "no stamp_duty{named} rate for buy on {exchange_name} {kind_name} is in force on {TODAY}"
                )]
            );
        });
    }
}

#[test]
fn a_range_with_no_day_held_before_the_first_rate_needs_no_stand_in() {
    let rows = stock_seed_rows();
    let long_ago = date!(2010 - 01 - 04);
    each(|instrument, exchange, kind| {
        let judged = charges(
            instrument,
            &rows,
            (exchange, kind),
            long_ago,
            [TODAY].into_iter(),
        );
        assert!(judged.on_own_rows(), "{exchange:?} {kind:?} {judged:?}");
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
