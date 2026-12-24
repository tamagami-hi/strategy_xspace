use crate::adjustments::finished;
use crate::app::Reply;
use crate::results::{Done, done_run, get};
use crate::run_folder::{DAY_1, DAY_2, view_folder, write_view};
use crate::runs::RUNS;
use arrow::ipc::reader::StreamReader;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::db::tables;
use ssp_core::backtest::left_out::LeftOutCycle;
use ssp_core::backtest::record::{BASE_VIEW, RUN_FILE, RunRecord};
use ssp_core::costs::units::NANO;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::equity::{EQUITY_FILE, EquityPoint};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::{read_json, write_json};
use ssp_core::results::settings::Settings;
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::results::view::ViewDay;
use std::collections::BTreeMap;
use std::io::Cursor;
use time::Date;

const MINUTE_MS: i64 = 60_000;
const LONG_DAY: usize = 15_000;
const MOST: usize = 20_000;

fn points_of(date: Date, minutes: usize) -> Vec<EquityPoint> {
    let open = date.midnight().assume_utc().unix_timestamp() * 1000;
    (0..minutes as i64)
        .map(|at| {
            let equity = (at * 7_919) % 10_007 - 5_000;
            EquityPoint {
                ts: open + at * MINUTE_MS / 60,
                date,
                realised: equity / 2,
                unrealised: equity - equity / 2,
                equity,
                open_positions: (at % 3) as i16,
            }
        })
        .collect()
}

async fn long_run(minutes: usize) -> (Done, usize) {
    let done = done_run().await;
    let charges = tables::charges(&done.app.pool).await.unwrap();
    let mut unmoved = done.finished.view(&charges, &Settings::default());
    for day in &mut unmoved.days {
        day.day.net_pnl = Some(64_000);
    }
    write_view(&done.folder, "base", &unmoved);
    let mut points = points_of(DAY_1, minutes);
    points.extend(points_of(DAY_2, minutes));
    write_table(&done.folder.join(EQUITY_FILE), &points).unwrap();
    (done, points.len())
}

fn values(reply: &Reply, name: &str) -> Vec<Option<i64>> {
    let points = reply.body["points"].as_array().unwrap();
    points.iter().map(|point| point[name].as_i64()).collect()
}

fn extremes(reply: &Reply, date: Date, name: &str) -> (Option<i64>, Option<i64>) {
    let points = reply.body["points"].as_array().unwrap();
    let of_date = points
        .iter()
        .filter(|point| point["date"] == date.to_string());
    let read: Vec<i64> = of_date.filter_map(|point| point[name].as_i64()).collect();
    (read.iter().min().copied(), read.iter().max().copied())
}

#[tokio::test]
async fn a_long_curve_is_sent_thinned_says_so_and_hides_no_extreme() {
    let (done, total) = long_run(LONG_DAY).await;
    let whole = get(&done, &done.owner, "equity?adjustment=base&most_points=all").await;
    assert_eq!(whole.status, 200, "{}", whole.text);
    assert_eq!(values(&whole, "ts").len(), total);
    assert_eq!(whole.body.get("thinned"), None);
    let sent = get(&done, &done.owner, "equity?adjustment=base").await;
    assert_eq!(
        sent.body["thinned"],
        json!({"points_total": total, "steps_per_day": 999})
    );
    assert_eq!(sent.body["resolution"], "downsampled");
    let stamps = values(&sent, "ts");
    assert!(stamps.len() <= MOST, "{}", stamps.len());
    assert!(stamps.is_sorted());
    for date in [DAY_1, DAY_2] {
        for name in [
            "equity_paise",
            "realised_paise",
            "unrealised_paise",
            "open_positions",
        ] {
            assert_eq!(
                extremes(&sent, date, name),
                extremes(&whole, date, name),
                "{name}"
            );
        }
    }
    let by_stamp = |reply: &Reply| -> BTreeMap<i64, Value> {
        let points = reply.body["points"].as_array().unwrap().iter();
        points
            .map(|point| (point["ts"].as_i64().unwrap(), point.clone()))
            .collect()
    };
    let every = by_stamp(&whole);
    assert!(
        by_stamp(&sent)
            .iter()
            .all(|(ts, point)| every.get(ts) == Some(point))
    );
    done.app.stop().await;
}

#[tokio::test]
async fn a_short_curve_is_sent_exactly_as_it_was_and_fewer_points_can_be_asked() {
    let (done, total) = long_run(300).await;
    let sent = get(&done, &done.owner, "equity?adjustment=base").await;
    let keys: Vec<&String> = sent.body.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["points", "resolution", "view"]);
    assert_eq!(values(&sent, "ts").len(), total);
    let few = get(&done, &done.owner, "equity?adjustment=base&most_points=100").await;
    assert!(values(&few, "ts").len() <= 100, "{}", few.text);
    assert_eq!(few.body["thinned"]["points_total"], json!(total));
    for asked in ["19", "none", "-5"] {
        let route = format!("equity?adjustment=base&most_points={asked}");
        let refused = get(&done, &done.owner, &route).await;
        assert_eq!(refused.status, 400, "{asked}: {}", refused.text);
        let details = &refused.body["error"]["details"];
        assert_eq!(details[0]["path"], "most_points", "{}", refused.text);
    }
    let day = get(&done, &done.owner, "equity?date=2026-10-29").await;
    assert_eq!(values(&day, "ts").len(), 300);
    let both = get(&done, &done.owner, "equity?date=2026-10-29&most_points=100").await;
    assert_eq!(both.status, 400, "{}", both.text);
    done.app.stop().await;
}

#[tokio::test]
async fn the_arrow_stream_is_thinned_alike_and_tagged() {
    let (done, total) = long_run(300).await;
    let route = "equity?adjustment=base&most_points=100";
    let json = get(&done, &done.owner, route).await;
    let path = format!("{}/{}/{route}&format=arrow", crate::runs::RUNS, done.run);
    let (status, _, bytes) = done.app.bytes(&path, &done.owner).await;
    assert_eq!(status, 200);
    let reader = StreamReader::try_new(Cursor::new(bytes), None).unwrap();
    let tagged = reader.schema().metadata().get("thinned").cloned().unwrap();
    let said: Value = serde_json::from_str(&tagged).unwrap();
    assert_eq!(said, json.body["thinned"]);
    assert_eq!(said["points_total"], json!(total));
    let rows: usize = reader.map(|batch| batch.unwrap().num_rows()).sum();
    assert_eq!(rows, values(&json, "ts").len());
    done.app.stop().await;
}

#[tokio::test]
async fn a_left_out_cycle_s_charges_are_in_no_point_of_a_thinned_curve() {
    let done = finished().await;
    let daily = view_folder(&done.folder, BASE_VIEW).join(DAILY_FILE);
    let days: Vec<ViewDay> = read_table(&daily).unwrap();
    let unmoved = days.into_iter().map(|day| ViewDay {
        pct_slippage: None,
        ..day
    });
    let days: Vec<ViewDay> = unmoved.collect();
    write_table(&daily, &days).unwrap();
    let dates = days.iter().map(|day| day.day.date);
    let points: Vec<EquityPoint> = dates.flat_map(|date| points_of(date, LONG_DAY)).collect();
    write_table(&done.folder.join(EQUITY_FILE), &points).unwrap();
    let route = async |asked: &str| {
        let path = format!("{RUNS}/{}/equity?adjustment=base{asked}", done.run);
        done.app.call(Method::GET, &path, &done.ann, None).await
    };
    let drawn = |reply: &Reply| -> BTreeMap<i64, Option<i64>> {
        let stamps = values(reply, "ts").into_iter().flatten();
        stamps.zip(values(reply, "equity_paise")).collect()
    };
    let counted = drawn(&route("&most_points=all").await);
    let trades: Vec<Trade> = read_table(&done.folder.join(TRADES_FILE)).unwrap();
    let gone = trades.last().unwrap();
    let mut record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    record.left_out_cycles = Some(vec![LeftOutCycle {
        entered: gone.entry_date,
        from_ts: gone.entry_ts,
        until_ts: gone.exit_ts.unwrap(),
        legs: vec!["ce_short".to_string()],
        trades: vec![gone.trade_id],
        last_mark_paise: None,
        last_mark_ts: None,
        reason: None,
    }]);
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    let whole = drawn(&route("&most_points=all").await);
    let sent = route("").await;
    assert_eq!(sent.body["thinned"]["points_total"], json!(points.len()));
    let thinned = drawn(&sent);
    assert!(thinned.len() < whole.len());
    let fills: Vec<Fill> = read_table(&done.folder.join(FILLS_FILE)).unwrap();
    let own = |fill: &&Fill| {
        fill.fill_id == gone.entry_fill_id || Some(fill.fill_id) == gone.exit_fill_id
    };
    let own: Vec<&Fill> = fills.iter().filter(own).collect();
    let opened = points_of(gone.entry_date, LONG_DAY)[0].ts;
    let last = points.iter().map(|point| point.ts).max().unwrap();
    let mut lifted = 0;
    for (ts, equity) in &thinned {
        assert_eq!(Some(equity), whole.get(ts), "{ts}");
        let within = (opened..last).contains(ts);
        let paid = own.iter().filter(|fill| within && fill.ts <= *ts);
        let paid: i128 = paid.map(|fill| fill.charges.total().unwrap()).sum();
        let more = i128::from(equity.unwrap() - counted[ts].unwrap()) * NANO;
        assert!((more - paid).abs() < NANO, "{ts}: {more} for {paid}");
        lifted += usize::from(paid >= NANO);
    }
    assert!(lifted > 0);
    done.app.stop().await;
}
