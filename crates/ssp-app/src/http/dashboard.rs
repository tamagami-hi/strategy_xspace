use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use std::path::Path;
use tower_http::services::{ServeDir, ServeFile};

const BUILT: &str = "/assets";
const KEPT: &str = "private, max-age=31536000, immutable";
const ASKED_AGAIN: &str = "no-cache";

async fn cached(request: Request, next: Next) -> Response {
    let built = request.uri().path().strip_prefix(BUILT);
    let built = built.is_some_and(|rest| rest.starts_with('/'));
    let mut response = next.run(request).await;
    let status = response.status();
    if status.is_success() || status == StatusCode::NOT_MODIFIED {
        let kept = HeaderValue::from_static(if built { KEPT } else { ASKED_AGAIN });
        response.headers_mut().insert(header::CACHE_CONTROL, kept);
    }
    response
}

pub fn dashboard(ui_dir: &Path) -> Router {
    let pages = ServeDir::new(ui_dir).fallback(ServeFile::new(ui_dir.join("index.html")));
    Router::new()
        .nest_service(BUILT, ServeDir::new(ui_dir.join("assets")))
        .fallback_service(pages)
        .layer(middleware::from_fn(cached))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/dashboard.rs"]
mod tests;
