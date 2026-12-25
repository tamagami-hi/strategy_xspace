use super::*;
use crate::splits::SplitKind;
use crate::tables::{ChargeBasis, ChargeComponent, ChargeSide};
use time::macros::date;

const DAY: Date = date!(2024 - 10 - 15);
const OCTOBER: Date = date!(2024 - 10 - 31);
const NOVEMBER: Date = date!(2024 - 11 - 28);
const FUTURE: InstrumentKind = InstrumentKind::StockFuture;
const OPTION: InstrumentKind = InstrumentKind::StockOption;

fn lot(id: i64, instrument_kind: InstrumentKind) -> LotSizeRow {
    LotSizeRow {
        id,
        underlying: "RELIANCE".to_string(),
        instrument_kind,
        lot_size: 500,
        first_expiry: NOVEMBER,
        verified: true,
    }
}

fn charge(id: i64, instrument_kind: InstrumentKind, effective_from: Date) -> ChargeRow {
    ChargeRow {
        id,
        exchange: Exchange::Nse,
        instrument_kind,
        component: ChargeComponent::Stt,
        side: ChargeSide::Sell,
        basis: ChargeBasis::Turnover,
        rate_ppb: 200_000,
        applies_to: None,
        effective_from,
        verified: true,
    }
}

fn bonus(symbol: &str) -> StockSplit {
    StockSplit {
        id: 1,
        symbol: symbol.to_string(),
        first_day: date!(2024 - 10 - 28),
        new_shares: 2,
        old_shares: 1,
        kind: Some(SplitKind::Bonus),
        confirmed: true,
        event: None,
    }
}

#[test]
fn a_day_names_the_stand_ins_of_the_contracts_and_kinds_it_is_asked_for() {
    let lot_sizes = [lot(1, FUTURE), lot(2, OPTION)];
    let later = date!(2024 - 11 - 01);
    let charges = [charge(3, FUTURE, later), charge(4, OPTION, DAY)];
    let splits = [bonus("RELIANCE"), bonus("INFY")];
    let september = date!(2024 - 09 - 26);
    let asked = OnADay {
        underlying: "RELIANCE",
        exchange: Exchange::Nse,
        date: DAY,
        lot_sizes: &lot_sizes,
        charges: &charges,
        splits: &splits,
    };
    let contracts = [(FUTURE, OCTOBER), (FUTURE, NOVEMBER), (FUTURE, september)];
    let found = asked.stand_ins(&contracts, &[FUTURE, OPTION]);
    let named = found.lot_sizes.iter();
    let named: Vec<_> = named
        .map(|lot| (lot.row, lot.lot_size, lot.from, lot.to))
        .collect();
    assert_eq!(
        named,
        [(1, 250, september, september), (1, 500, OCTOBER, OCTOBER)]
    );
    let charged: Vec<_> = found
        .charges
        .iter()
        .map(|one| (one.row, one.from, one.to))
        .collect();
    assert_eq!(charged, [(3, DAY, DAY)]);
    let of_another = OnADay {
        splits: &splits[1..],
        ..asked
    };
    let unscaled = of_another.stand_ins(&[(FUTURE, september)], &[]);
    assert_eq!(unscaled.lot_sizes[0].lot_size, 500);
    assert_eq!(unscaled.charges, []);
    assert!(asked.stand_ins(&[(OPTION, NOVEMBER)], &[OPTION]).is_empty());
}
