use crate::backtest::support::{Bench, fields, opening_second};
use crate::metrics::value::{Metric, Value};
use crate::results::path::{PATH_FILE, Stretch};
use crate::results::table::read_table;
use time::macros::date;

#[test]
fn the_base_view_walks_the_run_s_stored_second_path() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let (folder, summary) = bench.run(
        &document,
        fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29)),
    );
    let metrics = summary.unwrap().metrics;
    let path: Vec<Stretch> = read_table(&folder.path().join(PATH_FILE)).unwrap();
    let seconds: i64 = path.iter().map(|stretch| stretch.seconds).sum();
    assert!(seconds > 0);
    assert_eq!(metrics.intraday_max_drawdown.n, seconds as u64);
}

fn whole(metric: &Metric) -> i64 {
    match metric.value {
        Some(Value::Whole(value)) => value,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_intraday_drawdown_never_reads_below_the_daily_close_one() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let range = fields(date!(2026 - 08 - 27), date!(2026 - 10 - 29));
    let (_, summary) = bench.run(&document, range);
    let metrics = summary.unwrap().metrics;
    let (intraday, close) = (
        whole(&metrics.intraday_max_drawdown),
        whole(&metrics.max_drawdown),
    );
    assert!(close > 0, "a run with no drawdown proves nothing");
    assert!(intraday >= close, "{intraday} against {close}");
}
