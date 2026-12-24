use super::*;
use axum::http::StatusCode;

fn ok(body: Value) -> Answer {
    Answer {
        status: StatusCode::OK,
        body,
    }
}

fn strikes(paise: &[i64]) -> Value {
    Value::Array(
        paise
            .iter()
            .map(|strike| json!({"strike_paise": strike, "ce": {}, "pe": {}}))
            .collect(),
    )
}

#[test]
fn the_chain_keeps_that_many_strikes_each_side_of_the_spot() {
    let body = json!({"spot_paise": 2_405_000, "strikes": strikes(&[2_380_000, 2_390_000, 2_400_000, 2_410_000, 2_420_000, 2_430_000])});
    let cut = chain_cut(ok(body), &json!({"strikes_each_side": 2})).unwrap();
    let kept: Vec<i64> = cut["strikes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|strike| strike["strike_paise"].as_i64().unwrap())
        .collect();
    assert_eq!(kept, [2_390_000, 2_400_000, 2_410_000, 2_420_000]);
    assert_eq!(cut["strikes_left_out"], 2);
}

#[test]
fn a_chain_with_fewer_strikes_than_asked_keeps_them_all() {
    let body = json!({"spot_paise": 2_400_000, "strikes": strikes(&[2_390_000, 2_410_000])});
    let cut = chain_cut(ok(body), &json!({"strikes_each_side": 15})).unwrap();
    assert_eq!(cut["strikes"].as_array().unwrap().len(), 2);
    assert_eq!(cut["strikes_left_out"], 0);
}

#[test]
fn an_unknown_spot_refuses_and_says_why() {
    let body = json!({"spot_paise": null, "strikes": strikes(&[2_390_000])});
    let refused = chain_cut(ok(body), &json!({"strikes_each_side": 1})).unwrap_err();
    assert_eq!(refused.code(), "spot_unknown");
    assert!(
        refused.body()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("unknown")
    );
}

#[test]
fn a_range_with_no_day_keeps_none_and_counts_what_there_was() {
    let body = json!({
        "days": [{"date": "2026-10-28", "in_store": true}, {"date": "2026-10-29", "in_store": false}],
        "minute_days": ["2024-03-28"],
        "minute_expiries": {"2024-03-28": "2024-03-28"},
        "minutes_unreadable": [],
    });
    let asked = json!({"source": "index:NIFTY", "from": "2025-01-01", "to": "2025-01-31"});
    let cut = days_cut(ok(body), &asked).unwrap();
    assert_eq!(cut["days"], json!({"columns": [], "rows": []}));
    assert_eq!(cut["days_kept"], json!({"kept": 0, "of": 2}));
    assert_eq!(cut["minute_days"], json!([]));
    assert_eq!(cut["minute_expiries"], json!({}));
    assert_eq!(cut["minutes_unreadable"], json!([]));
}

#[test]
fn a_range_over_366_days_or_backwards_is_refused() {
    let long = days_ask(json!({"source": "stocks", "from": "2025-01-01", "to": "2026-01-02"}));
    assert!(matches!(long, Err(ToolError::BadArguments(_))));
    let backwards = days_ask(json!({"source": "stocks", "from": "2026-01-02", "to": "2026-01-01"}));
    assert!(matches!(backwards, Err(ToolError::BadArguments(_))));
    assert!(
        days_ask(json!({"source": "stocks", "from": "2025-01-01", "to": "2026-01-01"})).is_ok()
    );
}

#[test]
fn a_refusal_from_the_route_stays_the_routes() {
    let refused = Answer {
        status: StatusCode::CONFLICT,
        body: json!({"error": {"code": "scan_unread", "message": "no scan yet"}}),
    };
    let error = days_cut(refused, &json!({"from": "2026-01-01", "to": "2026-01-02"})).unwrap_err();
    assert_eq!(error.code(), "scan_unread");
}

#[test]
fn a_whole_day_of_minute_bars_fits_the_cap_at_the_largest_figures() {
    let bar = json!({
        "ts": 1_798_428_600_000_u64, "open_paise": 15_000_000, "high_paise": 15_000_000,
        "low_paise": 15_000_000, "close_paise": 15_000_000, "volume": 4_000_000_000_u64,
        "oi": 4_000_000_000_u64, "partial": false, "gapped": 0,
    });
    let body = json!({"source": "candles", "bars": vec![bar; 400], "refused_frames": 0,
        "day_files": [], "reason": null});
    let shown = bars_cut(ok(body), &json!({})).unwrap();
    assert_eq!(shown["bars"]["rows"].as_array().unwrap().len(), 400);
    let bytes = shown.to_string().len();
    assert!(bytes <= crate::mcp::call::MOST_BYTES, "{bytes} bytes");
}
