use super::{FIRST_SECOND_DAY, HybridBench, days_of, fills_of, hybrid_fields};
use crate::backtest::ohlc_support::{LOWEST_STRIKE, hybrid_seam, moved_lowest_strike, put_credit};
use crate::backtest::support::read_only;
use crate::candles::support::copied;
use crate::results::daily::{DailyRow, DataSource};
use crate::results::fills::Fill;
use serde_json::{Value, json};
use time::Date;
use time::macros::date;

const CANDLE_DAY: Date = date!(2026 - 10 - 16);
const TUESDAY: Date = date!(2026 - 10 - 20);
const WEDNESDAY: Date = date!(2026 - 10 - 21);

#[test]
fn a_contract_the_archive_s_next_day_lacks_leaves_out_its_own_cycle_alone() {
    let root = copied(&hybrid_seam());
    moved_lowest_strike(root.path(), CANDLE_DAY);
    let bench = HybridBench::over(root.path().to_path_buf());
    let mut json = put_credit();
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:16:00" });
    json["timing"]["exit_time"] = Value::Null;
    json["timing"]["no_reentry_after"] = Value::Null;
    json["filters"]["weekdays"] = json!(["fri", "tue"]);
    let mut leg = json["legs"][0].clone();
    leg["strike"] = json!({ "type": "strike_type", "selection": "OTM5" });
    json["legs"] = json!([leg]);
    let document = read_only(&json);
    let ran = |from: Date| -> (Vec<DailyRow>, Vec<Fill>) {
        let (folder, result) = bench.run(&document, hybrid_fields(from, WEDNESDAY));
        result.unwrap();
        (days_of(folder.path()), fills_of(folder.path()))
    };
    let (whole, fills) = ran(CANDLE_DAY);
    let (after, alone) = ran(TUESDAY);
    assert_eq!(i64::from(fills[0].key.strike_paise()), LOWEST_STRIKE + 1);
    let lost: Vec<(Date, Option<DataSource>)> = whole
        .iter()
        .filter(|day| day.is_lost())
        .map(|day| (day.date, day.data_source))
        .collect();
    assert_eq!(
        lost,
        [
            (CANDLE_DAY, Some(DataSource::Candles)),
            (FIRST_SECOND_DAY, Some(DataSource::Archive)),
        ]
    );
    assert_eq!(whole[2..], after[..]);
    assert!(after.iter().all(|day| day.gross_pnl.is_some()));
    let priced = |fills: &[Fill]| -> Vec<(i64, i64)> {
        let kept = fills.iter().filter(|fill| fill.date >= TUESDAY);
        kept.map(|fill| (fill.ts, fill.fill_price)).collect()
    };
    assert_eq!(priced(&fills), priced(&alone));
}
