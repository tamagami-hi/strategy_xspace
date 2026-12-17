use crate::app::TestApp;
use crate::archive::fixtures;
use std::io::Read;

const UNDERLYINGS: &str = "/api/v1/market/underlyings";

fn gunzip(body: &[u8]) -> Vec<u8> {
    let mut plain = Vec::new();
    flate2::read::GzDecoder::new(body)
        .read_to_end(&mut plain)
        .unwrap();
    plain
}

fn unzstd(body: &[u8]) -> Vec<u8> {
    zstd::decode_all(body).unwrap()
}

async fn archive_app() -> TestApp {
    let archive = fixtures();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await;
    crate::replays::scans_seen(&app).await;
    app
}

#[tokio::test]
async fn an_answer_leaves_compressed_in_the_encoding_the_client_accepts() {
    let app = archive_app().await;
    let admin = app.admin().await;
    let (status, headers, plain) = app.bytes(UNDERLYINGS, &admin).await;
    assert_eq!(status, 200);
    assert!(headers.get("content-encoding").is_none(), "{headers:?}");
    for (encoding, decode) in [("gzip", gunzip as fn(&[u8]) -> Vec<u8>), ("zstd", unzstd)] {
        let (status, headers, body) = app.accepting(UNDERLYINGS, &admin, encoding).await;
        assert_eq!(status, 200);
        assert_eq!(headers["content-encoding"], encoding, "{headers:?}");
        assert!(
            body.len() < plain.len(),
            "{encoding}: {} of {}",
            body.len(),
            plain.len()
        );
        assert_eq!(decode(&body), plain, "{encoding}");
    }
    app.stop().await;
}

#[tokio::test]
async fn an_event_stream_is_never_compressed() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let (status, headers, _) = app
        .accepting("/api/v1/jobs/stream", &admin, "gzip, zstd")
        .await;
    assert_eq!(status, 200);
    assert_eq!(headers["content-type"], "text/event-stream");
    assert!(headers.get("content-encoding").is_none(), "{headers:?}");
    app.stop().await;
}
