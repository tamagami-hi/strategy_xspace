use super::*;
use crate::format::{ARROW_TYPE, NEXT_CURSOR};
use crate::gate::Gate;
use crate::http::router;
use crate::http::tests::{fetch, open, state, state_on, with_session};
use crate::limits::{LimitSettings, TARGETS};
use axum::body::{Body, to_bytes};
use axum::http::{self, StatusCode, header};
use tower::ServiceExt;

const OPEN: &str = "2026-10-29T09:15:00%2B05:30";
const LATE: &str = "2026-10-29T09:15:02%2B05:30";
const END: &str = "2026-10-29T15:30:00%2B05:30";

fn v1(path: &str) -> String {
    format!("/api/feed/v1/{path}")
}

#[tokio::test]
async fn seconds_answer_rows_gaps_and_the_source_up_to_to() {
    let path = v1(&format!(
        "seconds?security_id=1&fields=spot_price&from={OPEN}&to={LATE}"
    ));
    let (status, body) = fetch(open(), &path).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["data"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["security_id"], 1);
    assert_eq!(rows[0]["key"], "IDX:NSE:NIFTY");
    assert!(rows[0]["spot_price"].as_i64().unwrap() > 0);
    assert_eq!(body["meta"]["source"], "archive");
    assert_eq!(body["meta"]["origin"], "chain:NIFTY");
    assert_eq!(body["meta"]["as_of_ts"], 1_793_245_502_000u64);
    assert_eq!(body["data"]["gaps"], json!([]));
}

#[tokio::test]
async fn each_seconds_refusal_is_the_plans() {
    for (path, status, code) in [
        (
            format!("seconds?security_id=1&from={OPEN}&to={LATE}"),
            StatusCode::BAD_REQUEST,
            "bad_request",
        ),
        (
            format!("seconds?security_id=1&fields=ltp&from={OPEN}&to={LATE}"),
            StatusCode::BAD_REQUEST,
            "unknown_field",
        ),
        (
            format!("seconds?fields=ltp&from={OPEN}&to={LATE}"),
            StatusCode::BAD_REQUEST,
            "bad_request",
        ),
        (
            format!("seconds?security_id=999999&fields=ltp&from={OPEN}&to={LATE}"),
            StatusCode::NOT_FOUND,
            "unknown_security",
        ),
        (
            format!(
                "seconds?security_id={}&fields=ltp&from={OPEN}&to={LATE}",
                vec!["1"; 51].join(",")
            ),
            StatusCode::PAYLOAD_TOO_LARGE,
            "span_too_large",
        ),
        (
            "seconds?security_id=1&fields=spot_price&from=2026-10-29&to=2026-10-31".to_string(),
            StatusCode::PAYLOAD_TOO_LARGE,
            "span_too_large",
        ),
        (
            "seconds?security_id=1&fields=spot_price&from=2026-08-27&to=2026-08-27T23:00:00%2B05:30"
                .to_string(),
            StatusCode::CONFLICT,
            "axis_untrusted",
        ),
    ] {
        let (found, body) = fetch(open(), &v1(&path)).await;
        assert_eq!(found, status, "{path}: {body}");
        assert_eq!(body["error"]["code"], code, "{path}");
    }
}

async fn raw(
    state: FeedState,
    path: &str,
    tag: Option<&str>,
) -> (StatusCode, http::HeaderMap, Vec<u8>) {
    let mut request = http::Request::get(path);
    if let Some(tag) = tag {
        request = request.header(header::IF_NONE_MATCH, tag);
    }
    let response = router(state)
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, headers, bytes.to_vec())
}

#[tokio::test]
async fn a_refused_parameter_answers_in_the_envelope_on_every_route() {
    for path in [
        "seconds?security_id=1&fields=spot_price",
        "snapshot?security_id=1&fields=spot_price",
        "candles?security_id=1&source=derived",
        "chain?ts=2026-10-29T09:15:00%2B05:30",
        "days?source=stocks",
        "stream?security_id=1&fields=spot_price",
        "instruments?limit=many",
        "underlyings?from=2026-10-29&from=2026-10-30",
        "instruments/%FF",
    ] {
        let (status, body) = fetch(open(), &v1(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        assert_eq!(body["error"]["code"], "bad_request", "{path}");
        assert!(body["error"]["message"].as_str().is_some(), "{path}");
        assert!(body["error"]["request_id"].as_str().is_some(), "{path}");
    }
}

#[tokio::test]
async fn a_field_named_twice_is_refused_wherever_fields_are_asked_for() {
    for path in [
        format!("seconds?security_id=1&fields=spot_price,spot_price&from={OPEN}&to={LATE}"),
        format!("snapshot?security_id=1&fields=spot_price,spot_price&ts={LATE}"),
        format!("stream?security_id=1&fields=spot_price,spot_price&from={OPEN}&to={LATE}"),
    ] {
        let (status, body) = fetch(open(), &v1(&path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        assert_eq!(body["error"]["code"], "bad_request", "{path}");
    }
}

#[tokio::test]
async fn csv_carries_the_same_values_as_json() {
    let query = format!("seconds?security_id=1&fields=spot_price&from={OPEN}&to={LATE}");
    let (_, json_body) = fetch(open(), &v1(&query)).await;
    let (status, headers, bytes) = raw(open(), &v1(&format!("{query}&format=csv")), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/csv")
    );
    let text = String::from_utf8(bytes).unwrap();
    let spot = json_body["data"]["rows"][0]["spot_price"].as_i64().unwrap();
    assert!(text.lines().nth(1).unwrap().ends_with(&format!(",{spot}")));
}

fn in_small_pages() -> FeedState {
    let settings = LimitSettings {
        page_bytes: 1,
        ..TARGETS
    };
    state(Gate::Development("consumer".to_string()), settings)
}

#[tokio::test]
async fn seconds_page_by_cursor_and_each_row_comes_once() {
    let query = format!("seconds?security_id=1&fields=spot_price&from={OPEN}&to={LATE}");
    let (_, whole) = fetch(open(), &v1(&query)).await;
    let expected = whole["data"]["rows"].as_array().unwrap();
    assert!(expected.len() > 1);
    assert_eq!(whole["meta"]["next_cursor"], Value::Null);
    assert_eq!(whole["meta"]["truncated_at"], Value::Null);
    let mut joined = Vec::new();
    let mut path = v1(&query);
    loop {
        let (status, body) = fetch(in_small_pages(), &path).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["rows"].as_array().unwrap().len(), 1);
        joined.extend(body["data"]["rows"].as_array().unwrap().clone());
        let Some(cursor) = body["meta"]["next_cursor"].as_str() else {
            assert_eq!(body["meta"]["truncated_at"], Value::Null);
            break;
        };
        assert_eq!(body["meta"]["truncated_at"], "limit");
        path = v1(&format!("{query}&cursor={cursor}"));
    }
    assert_eq!(&joined, expected);
    let (status, body) = fetch(open(), &format!("{}&cursor=12", v1(&query))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");
}

#[tokio::test]
async fn csv_and_arrow_carry_their_cursor_in_a_header() {
    let query = format!("seconds?security_id=1&fields=spot_price&from={OPEN}&to={LATE}");
    for format in ["csv", "arrow"] {
        let path = v1(&format!("{query}&format={format}"));
        let (status, headers, _) = raw(in_small_pages(), &path, None).await;
        assert_eq!(status, StatusCode::OK);
        let cursor = headers[NEXT_CURSOR].to_str().unwrap().to_string();
        let next = format!("{path}&cursor={cursor}");
        let (status, headers, _) = raw(in_small_pages(), &next, None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(headers.get(NEXT_CURSOR).is_none());
        let (_, headers, _) = raw(open(), &path, None).await;
        assert!(headers.get(NEXT_CURSOR).is_none());
    }
}

#[tokio::test]
async fn a_finished_day_is_tagged_and_the_tag_answers_304_without_a_body() {
    let path = v1(&format!(
        "seconds?security_id=1&fields=spot_price&from={OPEN}&to={LATE}"
    ));
    let (status, headers, _) = raw(open(), &path, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "private, max-age=86400");
    let tag = headers[header::ETAG].to_str().unwrap().to_string();
    let (status, headers, bytes) = raw(open(), &path, Some(&tag)).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert_eq!(headers[header::ETAG].to_str().unwrap(), tag);
    assert!(bytes.is_empty());
    let (status, _, _) = raw(open(), &path, Some("\"other\"")).await;
    assert_eq!(status, StatusCode::OK);
    let refused = v1(&format!("seconds?security_id=1&from={OPEN}&to={LATE}"));
    let (_, headers, _) = raw(open(), &refused, None).await;
    assert!(headers.get(header::ETAG).is_none());
    let (_, headers, _) = raw(open(), &v1("instruments?limit=1"), None).await;
    assert_eq!(headers[header::CACHE_CONTROL], "private, max-age=60");
}

async fn asking_arrow(path: &str, tag: &str) -> (StatusCode, http::HeaderMap) {
    let request = http::Request::get(path)
        .header(header::ACCEPT, ARROW_TYPE)
        .header(header::IF_NONE_MATCH, tag)
        .body(Body::empty())
        .unwrap();
    let response = router(open()).oneshot(request).await.unwrap();
    (response.status(), response.headers().clone())
}

#[tokio::test]
async fn the_tag_and_vary_keep_the_json_and_the_arrow_of_one_url_apart() {
    let path = v1(&format!(
        "seconds?security_id=1&fields=spot_price&from={OPEN}&to={LATE}"
    ));
    let (_, headers, _) = raw(open(), &path, None).await;
    assert_eq!(headers[header::VARY], "accept");
    let json_tag = headers[header::ETAG].to_str().unwrap().to_string();
    let (status, headers) = asking_arrow(&path, &json_tag).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], ARROW_TYPE);
    let arrow_tag = headers[header::ETAG].to_str().unwrap().to_string();
    assert_ne!(arrow_tag, json_tag);
    let (status, headers) = asking_arrow(&path, &arrow_tag).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert_eq!(headers[header::VARY], "accept");
}

#[tokio::test]
async fn a_snapshot_answers_each_field_with_its_own_time() {
    let path = v1(&format!(
        "snapshot?security_id=1&fields=spot_price&ts={LATE}"
    ));
    let (status, body) = fetch(open(), &path).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let field = &body["data"][0]["fields"]["spot_price"];
    assert!(field["value"].as_i64().unwrap() > 0);
    assert!(field["value_ts"].as_u64().unwrap() <= 1_793_245_502_000);
    assert_eq!(body["data"][0]["key"], "IDX:NSE:NIFTY");
}

#[tokio::test]
async fn the_chain_answers_its_strikes_with_both_sides() {
    let path = v1(&format!(
        "chain?underlying=NIFTY&ts={LATE}&strikes=atm%C2%B11"
    ));
    let (status, body) = fetch(open(), &path).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let strikes = body["data"]["strikes"].as_array().unwrap();
    assert_eq!(strikes.len(), 3);
    assert!(strikes[1]["strike_paise"].as_i64().unwrap() > 0);
    assert!(strikes[1]["ce"]["oi"].as_u64().is_some());
    assert!(strikes[1]["pe"]["volume"].as_u64().is_some());
    assert!(body["data"].get("forward_paise").is_none());
    assert_eq!(body["meta"]["origin"], "chain:NIFTY");
    assert!(strikes[1]["ce"].get("greeks_unknown").is_none());
    let (status, body) = fetch(open(), &format!("{path}&greeks=1")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let call = &body["data"]["strikes"][1]["ce"];
    assert!(call.get("delta").is_none(), "{call}");
    assert_eq!(call["greeks_unknown"], "no_risk_free_rate", "{call}");
    let (status, body) = fetch(open(), &v1("chain?underlying=NIFTY&ts=never")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_time");
}

#[tokio::test]
async fn candles_are_unconfigured_until_tickvault_writes_them_and_derived_says_so() {
    let path = v1(&format!(
        "candles?security_id=1&timeframe=1m&from={OPEN}&to={END}"
    ));
    let (status, body) = fetch(with_session(open()), &path).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "unconfigured");
    let (status, body) = fetch(with_session(open()), &format!("{path}&source=derived")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["meta"]["source"], "derived");
    assert_eq!(body["meta"]["origin"], "chain:NIFTY");
    let bar = &body["data"][0];
    assert_eq!(bar["ts_open"], 1_793_245_500_000u64);
    assert_eq!(bar["ts_close"], 1_793_245_560_000u64);
    assert!(bar["open_paise"].as_i64().unwrap() > 0);
    assert!(bar.get("volume").is_none());
    let (_, body) = fetch(open(), &format!("{path}&source=derived")).await;
    assert_eq!(body["error"]["code"], "unconfigured");
    let (status, body) = fetch(with_session(open()), &format!("{path}&source=derive")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");
}

#[tokio::test]
async fn instruments_page_by_cursor_and_one_answers_by_id_or_key() {
    let (status, body) = fetch(open(), &v1("instruments?kind=OPT&limit=2")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["kind"], "OPT");
    assert!(rows[0]["strike_paise"].as_i64().is_some());
    assert!(rows[0]["option_type"].as_str().is_some());
    let cursor = body["meta"]["next_cursor"].as_str().unwrap().to_string();
    assert_eq!(body["meta"]["truncated_at"], "limit");
    let next = v1(&format!("instruments?kind=OPT&limit=2&cursor={cursor}"));
    let (_, body) = fetch(open(), &next).await;
    assert_ne!(body["data"][0]["key"], rows[0]["key"]);
    let (status, body) = fetch(open(), &v1("instruments/1")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["key"], "IDX:NSE:NIFTY");
    let (status, body) = fetch(
        open(),
        &v1("instruments/OPT:NFO:NIFTY:2031-01-01:2420000:CE"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["data"].get("security_id").is_none());
    let (status, _) = fetch(open(), &v1("instruments/nothing")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, body) = fetch(open(), &v1("instruments?kind=EQ&limit=1")).await;
    let row = &body["data"][0];
    assert_eq!(row["tradingsymbol"], row["underlying"]);
}

#[tokio::test]
async fn every_data_route_refuses_a_request_without_a_token() {
    let closed = crate::http::tests::state(Gate::Closed, crate::limits::TARGETS);
    for path in [
        "seconds",
        "candles",
        "chain",
        "snapshot",
        "instruments",
        "instruments/1",
    ] {
        let (status, body) = fetch(closed.clone(), &v1(path)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(body["error"]["code"], "access_required");
    }
}

#[test]
fn paging_returns_every_row_once_and_a_cursor_that_is_no_number_is_refused() {
    let rows: Vec<u32> = (0..5).collect();
    let (first, next) = page(rows.clone(), None, 2).unwrap();
    assert_eq!((first, next.as_deref()), (vec![0, 1], Some("2")));
    let (second, next) = page(rows.clone(), Some("2"), 2).unwrap();
    assert_eq!((second, next.as_deref()), (vec![2, 3], Some("4")));
    let (last, next) = page(rows.clone(), Some("4"), 2).unwrap();
    assert_eq!((last, next), (vec![4], None));
    assert_eq!(page(rows, Some("x"), 2).unwrap_err().code(), "bad_request");
}

#[tokio::test]
async fn an_instrument_only_the_candle_files_hold_has_no_seconds() {
    let state = state_on(
        Gate::Development("consumer".into()),
        TARGETS,
        "registry.v1.candles.log",
    );
    let (_, body) = fetch(state.clone(), &v1("instruments/EQ:NSE:TCS")).await;
    let row = &body["data"];
    assert_eq!(
        (&row["security_id"], &row["has_seconds"]),
        (&json!(282), &json!(false))
    );
    let (_, body) = fetch(state, &v1("instruments/1")).await;
    assert_eq!(body["data"]["has_seconds"], true);
}
