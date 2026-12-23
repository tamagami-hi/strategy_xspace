use super::*;
use crate::mcp::call::MOST_BYTES;
use crate::mcp::support::{cut, most_of, size};
use axum::http::StatusCode;

const UNDERLYINGS: usize = 2_429;

fn underlyings() -> Answer {
    let entry = |index: usize| {
        let index_kind = index < 7;
        json!({
            "name": format!("UNDERLYING{index:04}"),
            "kind": if index_kind { "index" } else { "stock" },
            "exchange": "NSE", "backtestable": index < 200,
            "sources": if index < 200 { json!(["seconds", "minutes"]) } else { json!(["minutes"]) },
            "minute_instruments": ["options", "futures", "equity"],
            "instruments": [{"kind": "options", "days": 200, "reasons": []}], "reasons": [],
        })
    };
    let all: Vec<Value> = (0..UNDERLYINGS).map(entry).collect();
    Answer {
        status: StatusCode::OK,
        body: json!({"underlyings": all, "from": null, "to": null, "equity_days_unread": 0}),
    }
}

#[test]
fn the_underlyings_without_names_fit_the_cap_counted_by_kind_and_source_and_paged() {
    let shown = cut("list_underlyings", underlyings(), &json!({}));
    assert!(size(&shown) <= MOST_BYTES, "{}", size(&shown));
    assert_eq!(shown["counts"]["index"]["all"], 7);
    assert_eq!(shown["counts"]["index"]["seconds"], 7);
    assert_eq!(shown["counts"]["stock"]["minutes"], UNDERLYINGS - 7);
    assert_eq!(shown["counts"]["stock"]["seconds"], 193);
    assert_eq!(shown["total"], UNDERLYINGS);
    let kept = shown["underlyings"]["rows"].as_array().unwrap().len();
    assert_eq!(shown["next_offset"], kept);
    assert!(shown["left_out"].as_str().unwrap().contains("names"));
    let largest = json!({"limit": most_of("list_underlyings")});
    let shown = cut("list_underlyings", underlyings(), &largest);
    assert!(size(&shown) <= MOST_BYTES, "{}", size(&shown));
    let indices = cut("list_underlyings", underlyings(), &json!({"kind": "index"}));
    assert_eq!(indices["total"], 7);
    assert_eq!(indices["underlyings"]["rows"].as_array().unwrap().len(), 7);
    assert!(indices["next_offset"].is_null());
    let seconds = json!({"kind": "stock", "source": "seconds", "offset": 190});
    let last = cut("list_underlyings", underlyings(), &seconds);
    assert_eq!(last["total"], 193);
    assert_eq!(last["underlyings"]["rows"].as_array().unwrap().len(), 3);
}

#[test]
fn names_are_read_whole_so_they_take_no_filter_beside_them() {
    for (beside, value) in [
        ("kind", json!("index")),
        ("source", json!("minutes")),
        ("limit", json!(5)),
        ("offset", json!(5)),
    ] {
        let mut given = json!({"names": ["NIFTY"]});
        assert!(underlyings_ask(given.clone()).is_ok());
        given[beside] = value;
        let refused = underlyings_ask(given).unwrap_err();
        assert!(refused.body().to_string().contains(beside), "{refused:?}");
    }
}
