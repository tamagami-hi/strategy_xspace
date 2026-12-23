use super::*;
use crate::mcp::call::MOST_BYTES;
use crate::mcp::support::*;

const HEADLINES: [&str; 5] = ["net_pnl", "trades", "win_rate", "max_drawdown", "sharpe"];

fn lists() -> [(&'static str, Value, Value); 8] {
    let run = json!({"run_id": ID});
    let sweep = json!({"sweep_id": ID, "sort": "profit_factor"});
    [
        ("list_runs", run_row(), json!({})),
        ("list_shared_runs", shared_row(), json!({})),
        ("list_sweeps", sweep_row(), json!({})),
        ("get_sweep_trials", trial_row(), sweep),
        ("list_jobs", job_row(), json!({})),
        ("list_run_adjustments", adjustment_row(), run),
        ("list_strategies", strategy_row(), json!({})),
        ("list_analyses", analysis_row(), json!({})),
    ]
}

#[test]
fn every_list_s_default_page_and_its_largest_fit_the_cap_on_the_largest_rows_met() {
    for (name, row, asked) in lists() {
        for count in [DEFAULT_LIMIT as usize, most_of(name)] {
            let mut asked = asked.clone();
            asked["limit"] = json!(count);
            let shown = cut(name, page(&row, count), &asked);
            let bytes = size(&shown);
            assert!(
                bytes <= MOST_BYTES,
                "{name}: {count} rows are {bytes} bytes"
            );
            assert_eq!(shown["items"].as_array().unwrap().len(), count, "{name}");
        }
    }
}

#[test]
fn a_row_keeps_its_headline_figures_as_the_route_gave_them_and_says_where_the_rest_is() {
    let whole = metrics();
    for (name, row, asked) in lists() {
        if row.get("metrics").is_none() {
            continue;
        }
        let shown = cut(name, page(&row, 1), &asked);
        let item = &shown["items"][0];
        for metric in HEADLINES.into_iter().chain(["labels", "trades_counted"]) {
            assert_eq!(item["metrics"][metric], whole[metric], "{name}: {metric}");
        }
        assert!(item["metrics"].get("pnl_by_week").is_none(), "{name}");
        let left_out = shown["left_out"].as_str().unwrap();
        assert!(left_out.contains("get_run_metrics"), "{name}: {left_out}");
        for (field, value) in row.as_object().unwrap() {
            if field != "metrics" {
                assert_eq!(&item[field], value, "{name}: {field}");
            }
        }
    }
    let by_metric = json!({"sweep_id": ID, "sort": "profit_factor"});
    let trials = cut("get_sweep_trials", page(&trial_row(), 1), &by_metric);
    let sorted = &trials["items"][0]["metrics"]["profit_factor"];
    assert_eq!(sorted, &whole["profit_factor"]);
}

#[test]
fn a_row_with_no_metrics_yet_keeps_them_null() {
    let mut row = run_row();
    row["metrics"] = Value::Null;
    let shown = cut("list_runs", page(&row, 1), &json!({}));
    assert_eq!(shown["items"][0].get("metrics"), Some(&Value::Null));
    let mut row = sweep_row();
    row["best_trial"] = Value::Null;
    let shown = cut("list_sweeps", page(&row, 1), &json!({}));
    assert_eq!(shown["items"][0].get("best_trial"), Some(&Value::Null));
    let mut row = job_row();
    row["progress"] = Value::Null;
    let shown = cut("list_jobs", page(&row, 1), &json!({}));
    assert_eq!(shown["items"][0].get("progress"), Some(&Value::Null));
}

#[test]
fn a_sweep_s_row_names_its_objective_s_value_and_a_job_s_its_progress() {
    let whole = metrics();
    let sweeps = cut("list_sweeps", page(&sweep_row(), 1), &json!({}));
    let item = &sweeps["items"][0];
    let best = &item["best_trial"];
    assert_eq!(best["metrics"]["profit_factor"], whole["profit_factor"]);
    assert_eq!(best["parameters"], trial_row()["parameters"]);
    assert_eq!(best["run_id"], ID);
    assert_eq!(item["run_fields"]["date_from"], "2019-02-15");
    assert_eq!(item["run_fields"]["data_mode"], "ohlc");
    let left_out = sweeps["left_out"].as_str().unwrap();
    assert!(
        left_out.contains("why a null figure is unknown: get_run_metrics")
            && left_out.contains("validation: get_sweep"),
        "{left_out}"
    );
    let jobs = cut("list_jobs", page(&job_row(), 1), &json!({}));
    let progress = &jobs["items"][0]["progress"];
    assert_eq!(progress["days_total"], 2019);
    assert_eq!(progress["days_traded"], 384);
    assert!(progress.get("metrics").is_none() && progress.get("left_out").is_none());
    let left_out = jobs["left_out"].as_str().unwrap();
    assert!(
        left_out.contains("get_run gives a run's") && left_out.contains("counted"),
        "{left_out}"
    );
}

#[test]
fn a_run_s_adjustments_come_a_page_at_a_time_and_say_how_many_there_are() {
    let rows: Vec<Value> = (0..30)
        .map(|index| {
            let mut row = adjustment_row();
            row["created_ts"] = json!(index);
            row
        })
        .collect();
    let answer = || Answer {
        status: StatusCode::OK,
        body: json!({"current_adjustment_id": ID, "items": rows}),
    };
    let first = cut("list_run_adjustments", answer(), &json!({"run_id": ID}));
    assert_eq!(first["items"].as_array().unwrap().len(), 20);
    assert_eq!(
        (&first["total"], &first["next_offset"]),
        (&json!(30), &json!(20))
    );
    assert_eq!(first["current_adjustment_id"], ID);
    let asked = json!({"run_id": ID, "offset": 20});
    let last = cut("list_run_adjustments", answer(), &asked);
    assert_eq!(last["items"][0]["created_ts"], 20);
    assert_eq!(last["items"].as_array().unwrap().len(), 10);
    assert!(last["next_offset"].is_null());
}

#[test]
fn six_long_runs_compared_fit_the_cap_and_say_what_was_counted() {
    let run = json!({
        "run_id": ID, "name": NAME, "view": "base", "metrics": metrics(),
        "unknown": {"causes": [], "metrics": {}},
    });
    let body = json!({
        "runs": vec![run; 6], "dates": vec!["2024-05-18"; 2019], "daily": {ID: vec![1; 2019]},
        "filtered": {ID: []}, "only_in": {ID: []}, "correlations": [],
    });
    let answer = Answer {
        status: StatusCode::OK,
        body,
    };
    let shown = cut("compare_runs", answer, &json!({}));
    assert!(size(&shown) <= MOST_BYTES, "{}", size(&shown));
    let kept = &shown["runs"][5]["metrics"];
    assert_eq!(kept["net_pnl"], metrics()["net_pnl"]);
    assert_eq!(kept["calmar"], metrics()["calmar"]);
    let weeks = metrics()["pnl_by_week"]["value"].as_object().unwrap().len();
    assert_eq!(kept["pnl_by_week"]["value"], json!({"count": weeks}));
    assert!(
        shown["left_out"]
            .as_str()
            .unwrap()
            .contains("get_run_metrics")
    );
}
