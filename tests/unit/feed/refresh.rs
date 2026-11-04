use super::*;
use crate::http::tests::{fetch, open};
use axum::http::StatusCode;
use serde_json::json;

fn fixtures() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn listed(state: &crate::http::FeedState) {
    let listing = listing_of(&fixtures().join("archive"), 1_793_245_500_000).unwrap();
    *state.listing.write().unwrap() = Some(Arc::new(listing));
}

#[tokio::test]
async fn underlyings_answer_the_catalogue_in_data_with_nothing_of_its_own() {
    let state = open();
    listed(&state);
    let (status, body) = fetch(state, "/api/feed/v1/underlyings").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["meta"]["source"], "archive");
    let data = &body["data"];
    assert_eq!(data["include_untrusted_days"], json!(false));
    assert_eq!(data["as_of_ts"], 1_793_245_500_000u64);
    let names: Vec<&str> = data["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"NIFTY"), "{names:?}");
}

#[tokio::test]
async fn allow_untrusted_is_the_catalogues_include_untrusted_days_and_a_range_narrows_it() {
    let state = open();
    listed(&state);
    let path = "/api/feed/v1/underlyings?allow_untrusted=1&from=2026-10-29&to=2026-10-29";
    let (status, body) = fetch(state.clone(), path).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["include_untrusted_days"], json!(true));
    let backwards = "/api/feed/v1/underlyings?from=2026-10-30&to=2026-10-29";
    let (status, body) = fetch(state, backwards).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_time");
}

#[tokio::test]
async fn before_the_first_reload_the_catalogue_is_unconfigured() {
    let (status, body) = fetch(open(), "/api/feed/v1/underlyings").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "unconfigured");
}

#[test]
fn an_archive_with_no_indices_lists_no_days() {
    let empty = tempfile::tempdir().unwrap();
    let listing = listing_of(empty.path(), 7).unwrap();
    assert!(listing.days.is_empty());
    assert_eq!(listing.built_ts, 7);
}
