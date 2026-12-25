use crate::adjust::last_trades::last_trades;
use crate::adjust::view::{Adjusted, Stored, adjust_run};
use crate::backtest::candle::CandleRun;
use crate::backtest::input::RunSummary;
use crate::backtest::ohlc_support::{
    FRIDAY, LOWEST_STRIKE, OhlcBench, THURSDAY, WEDNESDAY, candles, leg, nifty_ending_after,
    nifty_without_lowest_strike, ohlc_fields, put_credit, run_week,
};
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{files_in, read_only};
use crate::candles::iv::IvForm;
use crate::candles::path::PathOrder;
use crate::candles::support::copied;
use crate::clock::unix_second;
use crate::exchange::UnderlyingKind;
use crate::exposure::support::{attribute_minutes, base_of, parts_sum, row_on};
use crate::metrics::slippage::{SlippageInput, slippage_analysis};
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{ChargeComponents, FILLS_FILE, Fill};
use crate::results::floors::SaleFloors;
use crate::results::json::read_json;
use crate::results::path::{PATH_FILE, Stretch};
use crate::results::settings::Settings;
use crate::results::table::{Table, read_table};
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::ViewDay;
use crate::spec::document::Document;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::TempDir;
use time::Date;
use time::macros::time;

const VIEW_TRADES: &str = "analysis/base/view/trades.parquet";
const GONE_FROM: usize = 200;
const ENDING: &str = "priced at its contract's last price in the data";

fn pair() -> Document {
    read_only(&pair_of())
}

fn pair_of() -> Value {
    let mut json = put_credit();
    json["timing"]["entry"]["at"] = json!("10:05:00");
    json["overall_risk"] = Value::Null;
    let sold = json!({ "type": "exact_strike", "strike_paise": LOWEST_STRIKE });
    let call = json!({ "type": "option", "side": "CE" });
    let put = json!({ "type": "option", "side": "PE" });
    let atm = json!({ "type": "strike_type", "selection": "ATM" });
    json["legs"] = json!([
        leg("ce_short", call, "sell", sold),
        leg("pe_short", put, "sell", atm)
    ]);
    json
}

struct Ran {
    folder: TempDir,
    summary: RunSummary,
}

impl Ran {
    fn of(root: &Path) -> Self {
        Self::with(root, &pair())
    }

    fn with(root: &Path, document: &Document) -> Self {
        let run = CandleRun {
            iv: Some(IvForm::Black76),
            ..candles(root, PathOrder::Adverse)
        };
        let fields = ohlc_fields(WEDNESDAY, FRIDAY);
        let (folder, summary) = OhlcBench::new().run(document, fields, &run);
        let summary = summary.unwrap();
        Self { folder, summary }
    }

    fn rows<T: Table>(&self, file: &str) -> Vec<T> {
        read_table(&self.folder.path().join(file)).unwrap()
    }

    fn on<T: Table>(&self, file: &str, date: Date, of: impl Fn(&T) -> Date) -> Vec<T> {
        let rows = self.rows::<T>(file).into_iter();
        rows.filter(|row| of(row) == date).collect()
    }

    fn adjusted(&self, fills: &[Fill], days: &[DailyRow], settings: &Settings) -> Adjusted {
        let path: Vec<Stretch> = self.rows(PATH_FILE);
        let trades: Vec<Trade> = self.rows(TRADES_FILE);
        let record: RunRecord = read_json(&self.folder.path().join(RUN_FILE)).unwrap();
        let stored = Stored {
            fills,
            trades: &trades,
            days,
            path: &path,
        };
        let run = crate::adjust::support::run(true);
        adjust_run(&stored, settings, &run, &record)
    }
}

fn week_whose_call_stops_trading_on_thursday() -> TempDir {
    let root = copied(&run_week());
    nifty_without_lowest_strike(root.path(), THURSDAY, GONE_FROM..375);
    root
}

fn said(labels: &[String]) -> Vec<&String> {
    let said = labels.iter();
    said.filter(|label| label.ends_with(ENDING)).collect()
}

#[test]
fn a_leg_that_stops_trading_before_its_exit_is_priced_at_its_last_trade_and_its_day_named() {
    let root = week_whose_call_stops_trading_on_thursday();
    let ran = Ran::of(root.path());
    let days: Vec<DailyRow> = ran.rows(DAILY_FILE);
    assert!(days.iter().all(|day| day.status == DayStatus::Traded));
    assert!(days.iter().all(|day| day.net_pnl.is_some()));
    let fills = ran.on(FILLS_FILE, THURSDAY, |fill: &Fill| fill.date);
    let exits: Vec<&Fill> = fills.iter().filter(|fill| !fill.opens).collect();
    let flagged: Vec<bool> = exits.iter().map(|fill| fill.unfilled_at_close).collect();
    assert_eq!(
        (exits.len(), flagged.iter().filter(|is| **is).count()),
        (2, 1)
    );
    let exit = exits.iter().find(|fill| fill.unfilled_at_close).unwrap();
    assert_eq!(i64::from(exit.key.strike_paise()), LOWEST_STRIKE);
    assert!(exit.charges.total().is_some());
    let traded = |event: &&Event| event.kind == "priced_at_last_trade";
    let events: Vec<Event> = ran.rows(EVENTS_FILE);
    let detail: Value = serde_json::from_str(&events.iter().find(traded).unwrap().detail).unwrap();
    let last = unix_second(THURSDAY, time!(09:15)) + 60 * GONE_FROM as u64;
    assert_eq!(detail["traded_ts"], json!(last * 1_000));
    assert_eq!(detail["price_paise"], json!(exit.fill_price));
    assert!(ran.summary.metrics.net_pnl.value.is_some());
    let known = &ran.summary.metrics.labels;
    let net = days[1].net_pnl.unwrap();
    let rupees = format!("{}₹", if net < 0 { "-" } else { "" });
    let label = said(known)[0];
    assert!(label.starts_with(&rupees), "{label}");
    let ending = " of the net P&L is from 1 day with an exit priced at its contract's last price in the data";
    assert!(label.ends_with(ending), "{label}");
}

#[test]
fn what_such_an_exit_slipped_is_unknown_and_the_net_is_not() {
    let root = week_whose_call_stops_trading_on_thursday();
    let ran = Ran::of(root.path());
    let days: Vec<DailyRow> = ran.rows(DAILY_FILE);
    let slipped: Vec<bool> = days
        .iter()
        .map(|day| day.spread_slippage.is_some())
        .collect();
    assert_eq!(slipped, [true, false, true]);
    assert!(days.iter().all(|day| day.net_pnl.is_some()));
    let metrics = &ran.summary.metrics;
    assert_eq!(metrics.slippage_measured.value, None);
    let (fills, trades) = (ran.rows(FILLS_FILE), ran.rows(VIEW_TRADES));
    let analysis = slippage_analysis(&SlippageInput {
        kind: UnderlyingKind::Index,
        fills: &fills,
        trades: &trades,
        kept: &days.iter().map(|day| day.date).collect(),
        percentage: None,
        floors: &SaleFloors::default(),
        events: &[],
    });
    assert_eq!((analysis.unknown_fills, analysis.unknown_trades), (1, 1));
    assert!(
        analysis
            .labels
            .contains(&"1 fill with no seen price".to_string())
    );
    assert!(metrics.net_pnl.value.is_some() && metrics.charges.value.is_some());
}

fn exiting_at(clock: &str) -> Document {
    let mut document = pair_of();
    document["timing"]["exit_time"] = json!(clock);
    document["timing"]["no_reentry_after"] = Value::Null;
    read_only(&document)
}

#[test]
fn a_file_that_ends_at_the_exit_loses_the_day_and_an_exit_on_the_session_s_last_minute_does_not() {
    let root = week_whose_call_stops_trading_on_thursday();
    let status = |root: &Path, clock: &str| {
        let ran = Ran::with(root, &exiting_at(clock));
        let view = ran
            .folder
            .path()
            .join("analysis/base/view")
            .join(DAILY_FILE);
        let days: Vec<ViewDay> = read_table(&view).unwrap();
        (days[1].day.status, days[1].day.net_pnl.is_some())
    };
    assert_eq!(status(root.path(), "15:29:45"), (DayStatus::Traded, true));
    assert_eq!(status(root.path(), "14:00:00"), (DayStatus::Traded, true));
    nifty_ending_after(root.path(), THURSDAY, 285);
    assert_eq!(status(root.path(), "14:00:00"), (DayStatus::NoData, false));
    assert_eq!(status(root.path(), "13:59:45"), (DayStatus::Traded, true));
}

#[test]
fn the_days_beside_it_and_a_run_that_never_meets_it_are_as_they_were() {
    let root = week_whose_call_stops_trading_on_thursday();
    let (ran, whole) = (Ran::of(root.path()), Ran::of(&run_week()));
    let days: [Vec<DailyRow>; 2] = [ran.rows(DAILY_FILE), whole.rows(DAILY_FILE)];
    assert_eq!((&days[0][0], &days[0][2]), (&days[1][0], &days[1][2]));
    assert_ne!(days[0][1], days[1][1]);
    assert!(said(&whole.summary.metrics.labels).is_empty());
    let events: Vec<Event> = whole.rows(EVENTS_FILE);
    assert!(
        events
            .iter()
            .all(|event| event.kind != "priced_at_last_trade")
    );
    assert!(files_in(whole.folder.path()).len() > 5);
}

#[test]
fn a_view_counts_the_day_with_its_own_costs_and_leaves_it_out_with_its_filter() {
    let root = week_whose_call_stops_trading_on_thursday();
    let ran = Ran::of(root.path());
    let (fills, days): (Vec<Fill>, Vec<DailyRow>) = (ran.rows(FILLS_FILE), ran.rows(DAILY_FILE));
    let one_percent = Settings {
        slippage_pct_ppb: Some(10_000_000),
        ..Settings::default()
    };
    let adjusted = ran.adjusted(&fills, &days, &one_percent);
    let found = last_trades(&fills, &adjusted.days, |date| date).unwrap();
    assert_eq!(found.days.keys().collect::<Vec<_>>(), [&THURSDAY]);
    let net = adjusted.days[1].day.net_pnl;
    assert!(net < days[1].net_pnl);
    assert_eq!((found.net_paise(), found.days[&THURSDAY].exits), (net, 1));
    assert_eq!(said(&adjusted.metrics.labels), [&found.label()]);
    let without = Settings {
        excluded_dates: Some(vec![THURSDAY]),
        ..Settings::default()
    };
    let filtered = ran.adjusted(&fills, &days, &without);
    assert!(said(&filtered.metrics.labels).is_empty());
}

#[test]
fn a_run_of_an_older_release_keeps_its_exit_s_charges_unknown_until_it_is_run_again() {
    let root = week_whose_call_stops_trading_on_thursday();
    let ran = Ran::of(root.path());
    let (mut fills, mut days): (Vec<Fill>, Vec<DailyRow>) =
        (ran.rows(FILLS_FILE), ran.rows(DAILY_FILE));
    for fill in fills.iter_mut().filter(|fill| fill.unfilled_at_close) {
        fill.charges = ChargeComponents::default();
    }
    (days[1].charges, days[1].net_pnl) = (None, None);
    let adjusted = ran.adjusted(&fills, &days, &Settings::default());
    assert_eq!(adjusted.days[1].day.net_pnl, None);
    assert_eq!(adjusted.metrics.net_pnl.value, None);
    assert!(said(&adjusted.metrics.labels).is_empty());
}

#[test]
fn the_attribution_of_such_a_day_adds_up_to_its_gross() {
    let root = week_whose_call_stops_trading_on_thursday();
    let ran = Ran::of(root.path());
    let stored = base_of(ran.folder.path());
    let attributed = attribute_minutes(root.path(), &stored, &OhlcBench::new().sessions);
    let days: Vec<DailyRow> = ran.rows(DAILY_FILE);
    for day in &days {
        let row = row_on(&attributed, day.date);
        assert_eq!(row.unknown, None, "{row:?}");
        let whole = parts_sum(row) + row.residual.unwrap();
        assert_eq!(Some(whole), day.gross_pnl, "{}", day.date);
    }
}
