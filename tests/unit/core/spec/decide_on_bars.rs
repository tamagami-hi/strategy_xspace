use crate::backtest::support::{example, read_only};
use crate::candles::names::Timeframe;
use crate::candles::path_day::FrameGrid;
use crate::spec::document::{DecisionBars, Document};
use crate::spec::ohlc_bench::{BELOW, Bench, Judged, OPEN, moment, spot_only};
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::schema::schema;
use crate::spec::series::{BarTimeframe, DataMode, check_run};
use crate::spec::support::{codes, edited, example_a, found};
use crate::spec::validate::Validation;
use crate::spec::values::ParamValue;
use serde_json::{Value, json};

fn deciding(bars: Value) -> Validation {
    edited(|doc| doc["timing"]["decide_on_bars"] = bars)
}

fn decided_on(bars: &str) -> Document {
    let mut json = example_a();
    json["timing"]["decide_on_bars"] = json!(bars);
    read_only(&json)
}

#[test]
fn decide_on_bars_reads_each_minute_timeframe_and_is_none_when_absent_or_null() {
    for (name, bars) in DecisionBars::CHOICES {
        let validation = deciding(json!(name));
        assert!(validation.valid(), "{name}: {:?}", validation.issues);
        let document = validation.document.unwrap();
        assert_eq!(document.timing.decide_on_bars, Some(bars));
        assert_eq!(bars.bar().name(), name);
        let written = serde_json::to_value(&document).unwrap();
        assert_eq!(written["timing"]["decide_on_bars"], json!(name));
    }
    for absent in [Value::Null, json!("gone")] {
        let validation = edited(|doc| match absent {
            Value::Null => doc["timing"]["decide_on_bars"] = Value::Null,
            _ => drop(
                doc["timing"]
                    .as_object_mut()
                    .unwrap()
                    .remove("decide_on_bars"),
            ),
        });
        let document = validation.document.unwrap();
        assert_eq!(document.timing.decide_on_bars, None);
        let written = serde_json::to_value(&document).unwrap();
        assert!(written["timing"].get("decide_on_bars").is_none());
    }
}

#[test]
fn a_day_bar_or_an_unknown_timeframe_is_refused_where_it_stands() {
    for refused in [json!("1d"), json!("2m"), json!(5)] {
        let validation = deciding(refused.clone());
        assert!(
            found(&validation, "E_TYPE", "/timing/decide_on_bars"),
            "{refused}: {:?}",
            validation.issues
        );
        assert!(validation.document.is_none());
    }
}

#[test]
fn the_timeframe_can_be_a_parameter_and_a_trial_s_value_replaces_it() {
    let mut json = example_a();
    json["timing"]["decide_on_bars"] = json!({ "param": "bars" });
    json["parameters"]["bars"] = json!({ "value": "5m", "sweep": { "values": ["1m", "5m"] } });
    let document = read_only(&json);
    let plain = resolve(&document, &defaults(&document.parameters)).unwrap();
    assert_eq!(plain.timing.decide_on_bars, Some(DecisionBars::M5));
    let mut values = defaults(&document.parameters);
    values.insert("bars".to_string(), ParamValue::Text("1m".to_string()));
    let trial = resolve(&document, &values).unwrap();
    assert_eq!(trial.timing.decide_on_bars, Some(DecisionBars::M1));
    json["parameters"]["bars"]["sweep"] = json!({ "values": ["1m", "1d"] });
    let refused = edited(|doc| *doc = json.clone());
    assert!(
        found(&refused, "E_PARAM_TYPE", "/parameters/bars/sweep/values/1"),
        "{:?}",
        codes(&refused)
    );
}

#[test]
fn deciding_on_bars_reads_each_strike_s_last_traded_price_so_a_mid_selection_price_is_refused() {
    let validation = edited(|doc| {
        doc["timing"]["decide_on_bars"] = json!("1m");
        doc["selection_price"] = json!("mid");
    });
    assert!(
        found(&validation, "E_TYPE", "/timing/decide_on_bars"),
        "{:?}",
        validation.issues
    );
    let alone = edited(|doc| doc["selection_price"] = json!("mid"));
    assert!(alone.valid(), "{:?}", alone.issues);
}

#[test]
fn the_schema_offers_the_field_as_an_optional_choice_that_takes_a_parameter() {
    let schema = schema();
    let timing = &schema["$defs"]["Timing"];
    assert!(timing["properties"].get("decide_on_bars").is_some());
    let required = timing["required"].as_array().unwrap();
    assert!(!required.contains(&json!("decide_on_bars")));
    let choices = schema["$defs"]["DecisionBars"].to_string();
    for (name, _) in DecisionBars::CHOICES {
        assert!(choices.contains(&format!("\"{name}\"")), "{choices}");
    }
    assert!(!choices.contains("\"1d\""), "{choices}");
    assert!(choices.contains("\"param\""), "{choices}");
}

#[test]
fn an_ohlc_or_hybrid_run_takes_the_field_only_at_its_own_bar_timeframe() {
    let document = decided_on("5m");
    assert_eq!(check_run(&document, DataMode::PerSecond, None), []);
    for mode in [DataMode::Ohlc, DataMode::Hybrid] {
        assert_eq!(check_run(&document, mode, Some(BarTimeframe::M5)), []);
        let refused = check_run(&document, mode, Some(BarTimeframe::M1));
        let named: Vec<(&str, &str)> = refused
            .iter()
            .map(|issue| (issue.code, issue.path.as_str()))
            .collect();
        assert_eq!(named, [("E_BAR_TIMEFRAME", "/timing/decide_on_bars")]);
        assert_eq!(
            refused[0].message,
            "a strategy deciding on 5m bars runs on candles only at bar_timeframe 5m, not 1m"
        );
    }
    let plain = example();
    assert_eq!(
        check_run(&plain, DataMode::Ohlc, Some(BarTimeframe::M1)),
        []
    );
}

fn decided_entry(document: Document, minutes: u32) -> Vec<(u64, String)> {
    let bench = Bench::new(document, &spot_only(&[[BELOW; 4]; 60]));
    let grid = FrameGrid::of(Timeframe::of_minutes(minutes).unwrap());
    let mut strategy = bench.strategy(Judged::Seconds).with_candle_frames(grid);
    let (mut sim, mut view) = (bench.sim(), bench.view());
    let frames = bench.seconds.iter().copied();
    for second in frames.filter(|second| grid.offset(*second).is_multiple_of(grid.point_seconds()))
    {
        view.advance(second);
        sim.fill_pending(&view, second);
        strategy.step(&mut view, &mut sim, moment(second, None));
    }
    strategy
        .events()
        .iter()
        .filter(|event| event.kind == "entry_delayed")
        .map(|event| (event.ts as u64 / 1_000, event.detail.clone()))
        .collect()
}

#[test]
fn on_candles_a_strategy_deciding_on_bars_enters_at_a_bar_s_close_not_at_its_open_or_extremes() {
    let plain = decided_entry(example(), 15);
    assert_eq!(plain, [(OPEN + 450, r#"{"seconds":150}"#.to_string())]);
    let on_bars = decided_entry(decided_on("15m"), 15);
    assert_eq!(on_bars, [(OPEN + 900, r#"{"seconds":600}"#.to_string())]);
}
