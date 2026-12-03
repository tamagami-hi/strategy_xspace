use super::conditions::condition;
use crate::backtest::support::{Bench, fields};
use crate::results::events::Event;
use crate::results::table::read_table;
use time::Date;
use time::macros::date;

const FIRST: Date = date!(2026 - 10 - 19);
const SECOND: Date = date!(2026 - 10 - 20);

#[test]
fn a_run_whose_first_day_starts_short_of_its_warm_up_says_so() {
    let rising = "(sma(bar(spot, \"1m\").close, 2) > 0) and time >= 09:20:00";
    let document = condition(["09:20:00", "14:20:00"], rising, 1, &[], |_| {});
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&document, fields(FIRST, FIRST));
    summary.unwrap();
    let events: Vec<Event> = read_table(&folder.path().join("events.parquet")).unwrap();
    let short: Vec<&Event> = events
        .iter()
        .filter(|event| event.kind == "warm_up_short")
        .collect();
    assert_eq!(short.len(), 1, "{events:?}");
    assert_eq!(short[0].date, FIRST);
    let detail: serde_json::Value = serde_json::from_str(&short[0].detail).unwrap();
    let missing = detail["short"][0]["bars_missing"].as_u64();
    assert!(missing.is_some_and(|bars| bars > 0), "{detail}");
    let warmed = bench.run(&document, fields(SECOND, SECOND)).0;
    let events: Vec<Event> = read_table(&warmed.path().join("events.parquet")).unwrap();
    assert!(events.iter().all(|event| event.kind != "warm_up_short"));
}
