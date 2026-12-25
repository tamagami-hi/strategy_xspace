use super::*;
use crate::splits::{SplitEvent, SplitKind};
use time::macros::date;

const KIND: InstrumentKind = InstrumentKind::StockFuture;
const OCTOBER: Date = date!(2024 - 10 - 31);
const NOVEMBER: Date = date!(2024 - 11 - 28);
const MARCH: Date = date!(2020 - 03 - 26);
const JUNE: Date = date!(2020 - 06 - 25);

fn row(id: i64, lot_size: i32, first_expiry: Date) -> LotSizeRow {
    LotSizeRow {
        id,
        underlying: "RELIANCE".to_string(),
        instrument_kind: KIND,
        lot_size,
        first_expiry,
        verified: true,
    }
}

fn split(first_day: Date, (new_shares, old_shares): (i32, i32)) -> StockSplit {
    StockSplit {
        id: 1,
        symbol: "RELIANCE".to_string(),
        first_day,
        new_shares,
        old_shares,
        kind: Some(SplitKind::Bonus),
        confirmed: true,
        event: None,
    }
}

fn bare(rows: &[LotSizeRow], expiries: &[Date]) -> Result<Option<BareLots>, Date> {
    bare_lots(
        rows,
        "RELIANCE",
        KIND,
        expiries.iter().map(|expiry| (*expiry, 0)),
    )
}

fn stood(
    rows: &[LotSizeRow],
    expiries: &[Date],
    splits: &[StockSplit],
) -> (Vec<LotStandIn>, Vec<NoLot>) {
    bare(rows, expiries).unwrap().unwrap().stood_in(splits)
}

fn lots(found: &[LotStandIn]) -> Vec<(i32, Date, Date)> {
    let each = found.iter();
    each.map(|lot| (lot.lot_size, lot.from, lot.to)).collect()
}

#[test]
fn contracts_before_the_first_row_take_its_lot_and_name_it() {
    let rows = [row(8, 500, NOVEMBER), row(9, 250, date!(2025 - 01 - 30))];
    let (found, none) = stood(&rows, &[OCTOBER, MARCH, NOVEMBER, JUNE], &[]);
    assert_eq!(none, []);
    let expected = LotStandIn {
        row: 8,
        underlying: "RELIANCE".to_string(),
        instrument_kind: KIND,
        lot_size: 500,
        row_lot_size: 500,
        first_expiry: NOVEMBER,
        before: Vec::new(),
        proposed: Vec::new(),
        from: MARCH,
        to: OCTOBER,
    };
    assert_eq!(found, [expected]);
}

#[test]
fn contracts_with_a_row_of_their_own_take_no_stand_in() {
    let rows = [row(8, 500, OCTOBER)];
    assert_eq!(bare(&rows, &[OCTOBER, NOVEMBER]), Ok(None));
    assert_eq!(bare(&rows, &[]), Ok(None));
}

#[test]
fn a_contract_stays_without_a_lot_where_no_row_or_no_single_row_is_the_nearest() {
    assert_eq!(bare(&[], &[OCTOBER, MARCH]), Err(MARCH));
    let another = LotSizeRow {
        underlying: "INFY".to_string(),
        ..row(8, 500, NOVEMBER)
    };
    assert_eq!(bare(&[another], &[OCTOBER]), Err(OCTOBER));
    let option = LotSizeRow {
        instrument_kind: InstrumentKind::StockOption,
        ..row(8, 500, NOVEMBER)
    };
    assert_eq!(bare(&[option], &[OCTOBER]), Err(OCTOBER));
    let tied = [row(8, 500, NOVEMBER), row(9, 250, NOVEMBER)];
    assert_eq!(bare(&tied, &[OCTOBER]), Err(OCTOBER));
    let tied_later = [
        row(7, 500, JUNE),
        row(8, 500, NOVEMBER),
        row(9, 250, NOVEMBER),
    ];
    assert_eq!(bare(&tied_later, &[MARCH, NOVEMBER]), Err(NOVEMBER));
}

#[test]
fn a_bonus_between_the_contract_and_the_row_is_taken_off_the_lot() {
    let rows = [row(8, 500, NOVEMBER)];
    let bonus = split(date!(2024 - 10 - 28), (2, 1));
    let september = date!(2024 - 09 - 26);
    let (found, none) = stood(
        &rows,
        &[september, OCTOBER, JUNE],
        std::slice::from_ref(&bonus),
    );
    assert_eq!(none, []);
    assert_eq!(
        lots(&found),
        [(250, JUNE, september), (500, OCTOBER, OCTOBER)]
    );
    assert_eq!(found[0].before, ["1:1 bonus of 2024-10-28"]);
    assert_eq!((found[0].row_lot_size, found[0].row), (500, 8));
    assert_eq!(found[1].before, Vec::<String>::new());
    let proposed = StockSplit {
        confirmed: false,
        ..bonus.clone()
    };
    let (held, _) = stood(&rows, &[september, OCTOBER], &[proposed]);
    assert_eq!(
        lots(&held),
        [(500, september, september), (500, OCTOBER, OCTOBER)]
    );
    assert_eq!(held[0].proposed, ["1:1 bonus of 2024-10-28"]);
    assert_eq!(held[1].proposed, Vec::<String>::new());
    let after_the_row = split(date!(2024 - 12 - 02), (2, 1));
    let (later, _) = stood(&rows, &[september], &[after_the_row]);
    assert_eq!(lots(&later), [(500, september, september)]);
}

#[test]
fn two_events_are_taken_off_one_after_the_other() {
    let rows = [row(8, 1000, NOVEMBER)];
    let splits = [
        split(date!(2021 - 01 - 04), (5, 1)),
        split(date!(2024 - 10 - 28), (2, 1)),
    ];
    let (found, none) = stood(&rows, &[MARCH, JUNE, date!(2022 - 01 - 27)], &splits);
    assert_eq!(none, []);
    assert_eq!(
        lots(&found),
        [
            (100, MARCH, JUNE),
            (500, date!(2022 - 01 - 27), date!(2022 - 01 - 27))
        ]
    );
    assert_eq!(
        found[0].before,
        ["4:1 bonus of 2021-01-04", "1:1 bonus of 2024-10-28"]
    );
}

#[test]
fn no_lot_is_carried_back_over_a_rights_issue_a_demerger_or_a_broken_share() {
    let rows = [row(8, 505, NOVEMBER)];
    let rights = StockSplit {
        event: Some(SplitEvent::Rights),
        ..split(date!(2020 - 05 - 14), (101, 100))
    };
    let (found, none) = stood(&rows, &[MARCH, JUNE], &[rights]);
    assert_eq!(lots(&found), [(505, JUNE, JUNE)]);
    let expected = NoLot {
        underlying: "RELIANCE".to_string(),
        instrument_kind: KIND,
        first_expiry: NOVEMBER,
        before: "rights issue of 2020-05-14".to_string(),
        first_day: date!(2020 - 05 - 14),
        from: MARCH,
        to: MARCH,
    };
    assert_eq!(none, [expected]);
    let demerger = StockSplit {
        event: Some(SplitEvent::Demerger),
        ..split(date!(2023 - 07 - 20), (5, 1))
    };
    let bonus = split(date!(2020 - 05 - 14), (2, 1));
    let (found, none) = stood(&rows, &[MARCH, JUNE], &[bonus.clone(), demerger]);
    assert_eq!(found, []);
    let named = none
        .iter()
        .map(|gap| (gap.before.as_str(), gap.from, gap.to));
    let named: Vec<_> = named.collect();
    assert_eq!(named, [("demerger of 2023-07-20", MARCH, JUNE)]);
    let (found, none) = stood(&rows, &[MARCH, JUNE], &[bonus]);
    assert_eq!(lots(&found), [(505, JUNE, JUNE)]);
    assert_eq!(none[0].before, "1:1 bonus of 2020-05-14");
}

#[test]
fn the_rows_with_the_stand_ins_serve_the_older_contracts_and_leave_the_rest_alone() {
    let rows = [row(8, 500, NOVEMBER), row(9, 250, date!(2025 - 01 - 30))];
    let bonus = split(date!(2024 - 10 - 28), (2, 1));
    let september = date!(2024 - 09 - 26);
    let (lot_sizes, no_lot) = stood(&rows, &[september, OCTOBER], &[bonus]);
    let stand_ins = super::super::StandIns {
        lot_sizes,
        no_lot,
        charges: Vec::new(),
    };
    let all = stand_ins.lot_rows(&rows);
    let size = |expiry| lot_size_in_force(&all, "RELIANCE", KIND, expiry).map(|row| row.lot_size);
    let found = [
        date!(2024 - 08 - 29),
        september,
        OCTOBER,
        NOVEMBER,
        date!(2025 - 02 - 27),
    ]
    .map(size);
    assert_eq!(found, [None, Some(250), Some(500), Some(500), Some(250)]);
    assert_eq!(all[..2], rows);
    let mut joined = stand_ins.clone();
    let (more, _) = stood(&rows, &[JUNE], &[]);
    joined.join(super::super::StandIns {
        lot_sizes: more,
        ..Default::default()
    });
    assert_eq!(
        lots(&joined.lot_sizes),
        [(250, september, september), (500, JUNE, OCTOBER)]
    );
}

#[test]
fn a_row_entered_since_that_serves_the_contract_keeps_the_stand_in_out() {
    let rows = [row(8, 500, NOVEMBER)];
    let (lot_sizes, _) = stood(&rows, &[JUNE, OCTOBER], &[]);
    let stand_ins = super::super::StandIns {
        lot_sizes,
        ..Default::default()
    };
    let lot_in = |rows: &[LotSizeRow], expiry| {
        let own = lot_size_in_force(rows, "RELIANCE", KIND, expiry);
        own.map(|row| (row.id, row.lot_size))
    };
    for first in [MARCH, JUNE] {
        let entered = [row(8, 500, NOVEMBER), row(9, 505, first)];
        let all = stand_ins.lot_rows(&entered);
        assert_eq!(all, entered, "{first}");
        assert_eq!(lot_in(&all, JUNE), Some((9, 505)), "{first}");
        assert!(stand_ins.used(&all, &[]).is_empty(), "{first}");
    }
    let later = [row(8, 500, NOVEMBER), row(9, 505, OCTOBER)];
    let all = stand_ins.lot_rows(&later);
    assert_eq!(lot_in(&all, JUNE), Some((8, 500)));
    assert_eq!(lot_in(&all, OCTOBER), Some((9, 505)));
    assert_eq!(stand_ins.used(&all, &[]), stand_ins);
    let another = LotSizeRow {
        underlying: "INFY".to_string(),
        ..row(9, 505, MARCH)
    };
    assert_eq!(
        stand_ins.lot_rows(&[row(8, 500, NOVEMBER), another]).len(),
        3
    );
}

#[test]
fn a_contract_no_lot_could_serve_is_no_longer_named_once_a_row_does() {
    let rights = StockSplit {
        event: Some(SplitEvent::Rights),
        ..split(date!(2020 - 05 - 14), (15, 14))
    };
    let rows = [row(8, 505, NOVEMBER)];
    let (lot_sizes, no_lot) = stood(&rows, &[MARCH], &[rights]);
    assert_eq!((lot_sizes.len(), no_lot.len()), (0, 1));
    let stand_ins = super::super::StandIns {
        no_lot,
        ..Default::default()
    };
    assert_eq!(stand_ins.used(&rows, &[]), stand_ins);
    let entered = [row(8, 505, NOVEMBER), row(9, 500, MARCH)];
    assert!(stand_ins.used(&entered, &[]).is_empty());
}
