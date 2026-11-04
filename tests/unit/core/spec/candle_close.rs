use crate::spec::series::{
    BarTimeframe, ChainColumn, DataMode, Series, check_run, columns, series,
};
use crate::spec::support::{edited, found};
use serde_json::json;
use std::collections::BTreeSet;

#[test]
fn candle_close_requires_a_typed_timeframe_and_roundtrips_every_supported_name() {
    for timeframe in BarTimeframe::ALL {
        let validation = edited(|doc| {
            doc["legs"][0]["risk"]["check_on"] =
                json!({"type":"candle_close","timeframe":timeframe.name()});
            doc["overall_risk"]["check_on"] =
                json!({"type":"candle_close","timeframe":timeframe.name()});
        });
        assert!(validation.valid(), "{:?}", validation.issues);
        let document = validation.document.unwrap();
        assert_eq!(
            serde_json::to_value(document.legs[0].risk.check_on).unwrap(),
            json!({"type":"candle_close","timeframe":timeframe.name()})
        );
        assert_eq!(
            series(&document),
            BTreeSet::from([Series::Seconds, Series::Bars(timeframe)])
        );
        assert!(columns(&document).contains(&ChainColumn::Volume));
        assert!(check_run(&document, DataMode::PerSecond, None).is_empty());
        assert!(
            check_run(&document, DataMode::Ohlc, Some(timeframe))
                .iter()
                .any(|issue| issue.code == "E_SERIES_FOR_MODE")
        );
    }
}

#[test]
fn candle_close_never_infers_a_missing_null_parameter_or_unlisted_timeframe() {
    for value in [
        json!(null),
        json!(""),
        json!("0m"),
        json!("2m"),
        json!({"param":"width"}),
    ] {
        let validation = edited(|doc| {
            doc["legs"][0]["risk"]["check_on"] = json!({"type":"candle_close","timeframe":value})
        });
        assert!(
            found(&validation, "E_TYPE", "/legs/0/risk/check_on/timeframe"),
            "{:?}",
            validation.issues
        );
    }
    let validation =
        edited(|doc| doc["legs"][0]["risk"]["check_on"] = json!({"type":"candle_close"}));
    assert!(found(
        &validation,
        "E_TYPE",
        "/legs/0/risk/check_on/timeframe"
    ));
}

#[test]
fn candle_close_schema_has_required_timeframe_and_no_default_or_extra_keys() {
    let schema = crate::spec::schema::schema();
    let variants = schema["$defs"]["CheckOn"]["oneOf"].as_array().unwrap();
    assert_eq!(variants.len(), 3);
    let candle = variants
        .iter()
        .find(|variant| variant["properties"]["type"]["const"] == "candle_close")
        .unwrap();
    assert_eq!(candle["required"], json!(["timeframe", "type"]));
    assert_eq!(candle["additionalProperties"], false);
    assert!(candle["properties"]["timeframe"].get("default").is_none());
    assert_eq!(
        schema["$defs"]["BarTimeframe"]["enum"],
        json!(["1m", "3m", "5m", "10m", "15m", "30m", "60m", "1d"])
    );
}
