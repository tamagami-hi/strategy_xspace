use super::*;
use axum::body::{Body, to_bytes};
use axum::http::StatusCode;
use std::fs;
use tower::ServiceExt;

const PAGE: &str = "<!doctype html><title>StrategySpace</title>";

fn built() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("assets")).unwrap();
    for (path, text) in [
        ("index.html", PAGE),
        ("favicon.svg", "<svg/>"),
        ("assets/index-Bsah7Rh3.js", "export {};"),
    ] {
        fs::write(dir.path().join(path), text).unwrap();
    }
    dir
}

async fn asked(ui: &Path, path: &str, since: Option<HeaderValue>) -> Response {
    let mut request = Request::get(path).body(Body::empty()).unwrap();
    if let Some(since) = since {
        request
            .headers_mut()
            .insert(header::IF_MODIFIED_SINCE, since);
    }
    dashboard(ui).oneshot(request).await.unwrap()
}

async fn body(response: Response) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[tokio::test]
async fn a_page_is_asked_about_again_each_time_it_opens() {
    let ui = built();
    for path in ["/", "/index.html", "/runs", "/runs/7", "/favicon.svg"] {
        let response = asked(ui.path(), path, None).await;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "no-cache",
            "{path}"
        );
    }
}

#[tokio::test]
async fn a_page_that_has_not_changed_is_answered_so_and_asked_about_again() {
    let ui = built();
    let first = asked(ui.path(), "/runs", None).await;
    let since = first.headers()[header::LAST_MODIFIED].clone();
    let again = asked(ui.path(), "/runs", Some(since)).await;
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(again.headers()[header::CACHE_CONTROL], "no-cache");
}

#[tokio::test]
async fn a_built_file_is_kept_since_its_name_is_its_content() {
    let ui = built();
    let response = asked(ui.path(), "/assets/index-Bsah7Rh3.js", None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "private, max-age=31536000, immutable"
    );
    assert_eq!(body(response).await, "export {};");
}

#[tokio::test]
async fn a_built_file_of_an_older_release_is_not_found_and_never_the_page() {
    let ui = built();
    let response = asked(ui.path(), "/assets/index-DRzicpKH.js", None).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(!response.headers().contains_key(header::CACHE_CONTROL));
    assert_eq!(body(response).await, "");
}
