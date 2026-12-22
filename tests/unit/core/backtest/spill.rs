use super::*;
use crate::results::support::{NANO, day, fill, gap_day, open_trade, trade, unknown_fill};
use time::macros::date;

fn stretch(date: time::Date, from_ts: i64, low: i64) -> Stretch {
    Stretch {
        date,
        from_ts,
        seconds: 60,
        low,
        high: i64::MAX,
        fall: i64::MIN,
        last: 0,
    }
}

fn three_days() -> Vec<DayRows> {
    let huge = i128::from(i64::MAX) * NANO + 7;
    let mut wide = fill(3);
    wide.charges.brokerage = Some(huge);
    wide.charges.stt = Some(-huge);
    vec![
        DayRows {
            fills: vec![fill(1), unknown_fill(2)],
            trades: vec![trade(1)],
            days: vec![day()],
            path: vec![stretch(date!(2026 - 10 - 26), 1, -5)],
        },
        DayRows {
            days: vec![gap_day()],
            ..DayRows::default()
        },
        DayRows {
            fills: vec![wide],
            trades: vec![open_trade(2)],
            days: vec![day()],
            path: vec![
                stretch(date!(2026 - 10 - 28), 2, 7),
                stretch(date!(2026 - 10 - 28), 3, 9),
            ],
        },
    ]
}

#[test]
fn a_spill_reads_back_every_row_it_was_given_in_order() {
    let folder = tempfile::tempdir().unwrap();
    let mut spill = RowSpill::create(folder.path()).unwrap();
    let mut whole = DayRows::default();
    for rows in three_days() {
        whole.fills.extend(rows.fills.clone());
        whole.trades.extend(rows.trades.clone());
        whole.days.extend(rows.days.clone());
        whole.path.extend(rows.path.clone());
        spill.append(rows).unwrap();
    }
    assert_eq!(spill.written(), (3, 2));
    assert_eq!(spill.rows().unwrap(), whole);
    assert_eq!(spill.read().unwrap(), whole);
    assert_eq!(whole.days[0].regime_labels["vix_bucket"], "mid");
}

#[test]
fn a_read_spill_leaves_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let mut spill = RowSpill::create(folder.path()).unwrap();
    spill.append(three_days().remove(0)).unwrap();
    assert!(folder.path().join(SPILL_FILE).is_file());
    spill.read().unwrap();
    assert!(std::fs::read_dir(folder.path()).unwrap().next().is_none());
    let empty = RowSpill::create(folder.path()).unwrap();
    assert_eq!(empty.read().unwrap(), DayRows::default());
}
