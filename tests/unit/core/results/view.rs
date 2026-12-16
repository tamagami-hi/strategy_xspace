use super::*;
use crate::results::daily::DAILY_FILE;
use crate::results::json::{read_json, write_json};
use crate::results::settings::{SlippageScope, SpecialSessions, VixAt, VixFilter, VixOp};
use crate::results::support::{day, gap_day, open_trade, trade};
use crate::results::table::{read_table, write_table};
use crate::results::trades::TRADES_FILE;
use time::macros::date;

fn names(fields: Vec<Field>) -> Vec<String> {
    fields.iter().map(|f| f.name().clone()).collect()
}

#[test]
fn a_view_s_daily_table_is_the_daily_columns_then_kept_removed_by_and_the_percentage() {
    let daily = names(DailyRow::daily_fields());
    let view = names(<ViewDay as Table>::fields());
    assert_eq!(view[..daily.len()], daily[..]);
    assert_eq!(view[daily.len()..], ["kept", "removed_by", "pct_slippage"]);
    let trades = names(Trade::trade_fields());
    let view = names(<ViewTrade as Table>::fields());
    assert_eq!(view[..trades.len()], trades[..]);
    assert_eq!(view[trades.len()..], ["pct_slippage"]);
}

#[test]
fn a_view_s_days_and_trades_round_trip() {
    let folder = tempfile::tempdir().unwrap();
    let days = vec![
        ViewDay {
            day: day(),
            kept: true,
            removed_by: None,
            pct_slippage: Some(1_011),
        },
        ViewDay {
            day: gap_day(),
            kept: false,
            removed_by: Some("dte".to_string()),
            pct_slippage: None,
        },
    ];
    let trades = vec![
        ViewTrade {
            trade: trade(1),
            pct_slippage: Some(5_036_250_000_000),
        },
        ViewTrade {
            trade: open_trade(2),
            pct_slippage: None,
        },
    ];
    let (daily, traded) = (
        folder.path().join(DAILY_FILE),
        folder.path().join(TRADES_FILE),
    );
    write_table(&daily, &days).unwrap();
    write_table(&traded, &trades).unwrap();
    assert_eq!(read_table::<ViewDay>(&daily).unwrap(), days);
    assert_eq!(read_table::<ViewTrade>(&traded).unwrap(), trades);
}

#[test]
fn view_json_round_trips_with_its_settings() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(VIEW_FILE);
    let record = ViewRecord {
        settings: Settings {
            slippage_pct_ppb: Some(5_000_000),
            slippage_scope: SlippageScope::EntryOnly,
            vix: Some(VixFilter {
                op: VixOp::Above,
                value_x100: 1_500,
                at: VixAt::Entry,
                origin: None,
            }),
            dte: Some(vec![0, 1, 2]),
            weekdays: None,
            excluded_dates: Some(vec![date!(2026 - 08 - 15)]),
            regimes: None,
            special_sessions: SpecialSessions::Include,
        },
        capital_paise: Some(50_000_000),
        risk_free_rates: vec![RateUsed {
            id: 3,
            effective_from: date!(2026 - 06 - 06),
            rate_ppb: 55_000_000,
        }],
        sessions_per_year: Some(253.4),
        kept_days: 51,
        removed_days: BTreeMap::from([("dte".to_string(), 12), ("vix".to_string(), 5)]),
        gap_days: 2,
        strategy: StrategyVersion {
            strategy_id: "0190f3a2-7c1e-7d4b-9a55-2f0c6f1b9e01".to_string(),
            version: 3,
        },
        ssp_core_version: "0.1.0".to_string(),
    };
    write_json(&path, &record).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(r#""ssp_schema": 2"#), "{text}");
    assert!(text.contains(r#""effective_from": "2026-06-06""#), "{text}");
    assert!(
        text.contains(
            r#""excluded_dates": [
      "2026-08-15"
    ]"#
        ),
        "{text}"
    );
    assert_eq!(read_json::<ViewRecord>(&path).unwrap(), record);
}
