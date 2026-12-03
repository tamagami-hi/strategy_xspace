use crate::backtest::support::{Bench, example, fields};
use crate::clock::unix_second;
use crate::metrics::value::Metric;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{DecisionPrices, FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::{Table, read_table};
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::ViewDay;
use std::path::Path;
use time::macros::{date, time};
use time::{Date, Time};

const DAY_1: Date = date!(2026 - 10 - 26);
const DAY_2: Date = date!(2026 - 10 - 28);

type Row = (i64, i64, u16, Side, i64, FillReason, Option<i64>, i32);
type TradeLine = (u16, i64, Option<i64>, Option<i64>, FillReason, i16);
type Totals = (DayStatus, i32, Option<i64>, Option<i64>, Option<i64>);
type Facts = (
    Option<i16>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    i32,
);
type Booked = (bool, Option<i64>, Option<i64>, Option<i64>);

fn ms(date: Date, at: Time) -> i64 {
    unix_second(date, at) as i64 * 1000
}

fn fill(
    date: Date,
    [filled, decided]: [Time; 2],
    (leg, side): (u16, Side),
    price: i64,
    reason: FillReason,
    slippage: i64,
) -> Row {
    let (filled, decided) = (ms(date, filled), ms(date, decided));
    (filled, decided, leg, side, price, reason, Some(slippage), 0)
}

fn read<T: Table>(folder: &Path, name: &str) -> Vec<T> {
    read_table(&folder.join(name)).unwrap()
}

#[test]
fn example_a_over_its_two_fixture_days_makes_the_fills_worked_out_by_hand() {
    use FillReason::{Entry, OverallSl, ReEntry, StopLoss, TimeExit};
    use Side::{Buy, Sell};
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&example(), fields(DAY_1, DAY_2));
    let summary = summary.unwrap();
    assert_eq!((summary.days_total, summary.days_traded), (2, 2));
    let fills: Vec<Fill> = read(folder.path(), FILLS_FILE);
    let found: Vec<Row> = fills
        .iter()
        .map(|f| {
            let (price, delay) = (f.fill_price, f.fill_delay_seconds);
            (
                f.ts,
                f.decision_ts,
                f.leg,
                f.side,
                price,
                f.reason,
                f.spread_slippage,
                delay,
            )
        })
        .collect();
    let (ce, pe) = (0, 1);
    let want = [
        fill(
            DAY_1,
            [time!(09:20:01), time!(09:20:00)],
            (ce, Sell),
            10_140,
            Entry,
            1_950,
        ),
        fill(
            DAY_1,
            [time!(09:20:01), time!(09:20:00)],
            (pe, Sell),
            9_685,
            Entry,
            1_625,
        ),
        fill(
            DAY_1,
            [time!(11:42:18), time!(11:42:17)],
            (ce, Buy),
            12_710,
            StopLoss,
            2_275,
        ),
        fill(
            DAY_1,
            [time!(13:05:45), time!(13:05:44)],
            (ce, Sell),
            10_125,
            ReEntry,
            650,
        ),
        fill(
            DAY_1,
            [time!(14:00:01), time!(14:00:00)],
            (pe, Buy),
            12_120,
            StopLoss,
            845,
        ),
        fill(
            DAY_1,
            [time!(15:15:01), time!(15:15:00)],
            (ce, Buy),
            9_020,
            TimeExit,
            1_300,
        ),
        fill(
            DAY_2,
            [time!(09:20:03), time!(09:20:02)],
            (ce, Sell),
            39_940,
            Entry,
            3_900,
        ),
        fill(
            DAY_2,
            [time!(09:20:03), time!(09:20:02)],
            (pe, Sell),
            37_960,
            Entry,
            2_600,
        ),
        fill(
            DAY_2,
            [time!(10:10:01), time!(10:10:00)],
            (ce, Buy),
            50_000,
            StopLoss,
            4_875,
        ),
        fill(
            DAY_2,
            [time!(10:10:02), time!(10:10:01)],
            (pe, Buy),
            38_600,
            OverallSl,
            6_500,
        ),
    ];
    assert_eq!(found, want);
    let ids: Vec<u32> = fills.iter().map(|f| f.fill_id).collect();
    assert_eq!(ids, (1..=10).collect::<Vec<u32>>());
    assert!(
        fills
            .iter()
            .all(|f| (f.quantity, f.lots, f.lot_size) == (65, 1, 65))
    );
    let key = |f: &Fill| bench.registry.key(f.security_id).unwrap().spelling();
    assert_eq!(key(&fills[0]), "OPT:NFO:NIFTY:2026-10-27:2500000:CE");
    assert_eq!(key(&fills[4]), "OPT:NFO:NIFTY:2026-10-27:2500000:PE");
    assert_eq!(key(&fills[9]), "OPT:NFO:NIFTY:2026-11-03:2500000:PE");
    let decided = DecisionPrices {
        ltp: Some(9_710),
        bid: Some(9_700),
        ask: Some(9_720),
    };
    assert_eq!(fills[1].decision, decided);
    assert_eq!(fills[0].charges.total(), Some(3_625_758_049_400));
    assert_eq!(fills[2].charges.total(), Some(2_732_126_049_100));
    assert_eq!(fills[9].charges.total(), Some(3_490_138_906_000));
}

#[test]
fn example_a_s_trades_and_days_are_its_fills_booked_and_charged() {
    use FillReason::{OverallSl, StopLoss, TimeExit};
    let bench = Bench::examples();
    let (folder, _) = bench.run(&example(), fields(DAY_1, DAY_2));
    let trades: Vec<Trade> = read(folder.path(), TRADES_FILE);
    let found: Vec<TradeLine> = trades
        .iter()
        .map(|t| {
            (
                t.leg,
                t.entry_price,
                t.exit_price,
                t.gross_pnl,
                t.exit_reason,
                t.re_entry_count,
            )
        })
        .collect();
    let want: [TradeLine; 5] = [
        (0, 10_140, Some(12_710), Some(-167_050), StopLoss, 0),
        (1, 9_685, Some(12_120), Some(-158_275), StopLoss, 0),
        (0, 10_125, Some(9_020), Some(71_825), TimeExit, 1),
        (0, 39_940, Some(50_000), Some(-653_900), StopLoss, 0),
        (1, 37_960, Some(38_600), Some(-41_600), OverallSl, 0),
    ];
    assert_eq!(found, want);
    assert_eq!((trades[0].vix_entry, trades[3].dte), (Some(1_525), Some(6)));
    let days: Vec<DailyRow> = read(folder.path(), DAILY_FILE);
    let totals: Vec<(Totals, Option<i64>)> = days
        .iter()
        .map(|d| {
            (
                (
                    d.status,
                    d.trades,
                    d.gross_pnl,
                    d.spread_slippage,
                    d.charges,
                ),
                d.net_pnl,
            )
        })
        .collect();
    let traded = DayStatus::Traded;
    let want_totals = [
        (
            (traded, 3, Some(-253_500), Some(8_645), Some(18_890)),
            Some(-272_390),
        ),
        (
            (traded, 2, Some(-695_500), Some(17_875), Some(21_759)),
            Some(-717_259),
        ),
    ];
    assert_eq!(totals, want_totals);
    let facts: Vec<Facts> = days
        .iter()
        .map(|d| {
            (
                d.dte_nearest,
                d.vix_open,
                d.vix_entry,
                d.vix_close,
                d.spot_open,
                d.spot_close,
                d.gaps,
            )
        })
        .collect();
    let want_facts: [Facts; 2] = [
        (
            Some(1),
            Some(1_500),
            Some(1_525),
            Some(1_600),
            Some(2_498_200),
            Some(2_498_900),
            22_476,
        ),
        (
            Some(6),
            Some(1_700),
            Some(1_710),
            Some(1_680),
            Some(2_510_000),
            Some(2_503_500),
            22_489,
        ),
    ];
    assert_eq!(facts, want_facts);
    assert_eq!(days[0].first_entry_ts, Some(ms(DAY_1, time!(09:20:00))));
    assert_eq!(days[1].first_entry_ts, Some(ms(DAY_2, time!(09:20:02))));
}

#[test]
fn example_a_s_events_say_why_it_waited_re_armed_and_stopped() {
    let bench = Bench::examples();
    let (folder, _) = bench.run(&example(), fields(DAY_1, DAY_2));
    let events: Vec<Event> = read(folder.path(), EVENTS_FILE);
    let kinds: Vec<(i64, &str, Option<u16>, &str)> = events
        .iter()
        .filter(|e| e.kind != "order")
        .map(|e| (e.ts, e.kind.as_str(), e.leg, e.detail.as_str()))
        .collect();
    let armed = r#"{"on":"stop_loss"}"#;
    let want = [
        (ms(DAY_1, time!(11:42:17)), "re_entry_armed", Some(0), armed),
        (ms(DAY_1, time!(14:00:00)), "re_entry_armed", Some(1), armed),
        (
            ms(DAY_2, time!(09:20:02)),
            "entry_delayed",
            None,
            r#"{"seconds":2}"#,
        ),
        (ms(DAY_2, time!(10:10:00)), "re_entry_armed", Some(0), armed),
        (
            ms(DAY_2, time!(10:10:01)),
            "overall_stop",
            None,
            r#"{"mtm_paise":-689000}"#,
        ),
    ];
    assert_eq!(kinds, want);
}

#[test]
fn example_a_s_base_view_keeps_both_days_and_books_half_a_percent_against_it() {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&example(), fields(DAY_1, DAY_2));
    let summary = summary.unwrap();
    let view = folder.path().join("analysis").join("base").join("view");
    let days: Vec<ViewDay> = read(&view, DAILY_FILE);
    let booked: Vec<Booked> = days
        .iter()
        .map(|d| (d.kept, d.pct_slippage, d.day.charges, d.day.net_pnl))
        .collect();
    let want: [Booked; 2] = [
        (true, Some(20_735), Some(18_876), Some(-293_111)),
        (true, Some(54_113), Some(21_723), Some(-771_336)),
    ];
    assert_eq!(booked, want);
    let metrics = &summary.metrics;
    assert_eq!(metrics.net_pnl, Metric::paise(Some(-1_064_447), 2));
    assert_eq!(metrics.gross_pnl, Metric::paise(Some(-949_000), 2));
    assert_eq!(metrics.trades, Metric::count(2, 2));
    assert_eq!(metrics.legs, Metric::count(5, 5));
    let unverified = "charges from unverified rates";
    assert!(metrics.labels.iter().any(|label| label == unverified));
}
