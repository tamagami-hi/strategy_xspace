use super::*;
use crate::app::ACCESS_EMAIL;
use std::time::Duration as Wait;

const STREAMS: usize = 16;

async fn open(app: &TestApp, auth: &Auth) -> reqwest::Response {
    let mut request = reqwest::Client::new().get(app.url("/api/v1/jobs/stream"));
    if let Some(email) = &auth.email {
        request = request.header("cf-access-jwt-assertion", app.token(email));
    }
    if let Some(cookie) = &auth.cookie {
        request = request.header("cookie", format!("ssp_session={cookie}"));
    }
    request.send().await.unwrap()
}

async fn every(app: &TestApp, auth: &Auth) -> Vec<reqwest::Response> {
    let mut streams = Vec::new();
    for _ in 0..STREAMS {
        let response = open(app, auth).await;
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-type"], "text/event-stream");
        streams.push(response);
    }
    let response = open(app, auth).await;
    assert_eq!(response.status(), 429);
    assert_eq!(response.headers()["retry-after"], "1");
    assert_eq!(
        response.json::<serde_json::Value>().await.unwrap()["error"]["code"],
        "rate_limited"
    );
    streams
}

async fn after_disconnect(app: &TestApp, auth: &Auth) -> reqwest::Response {
    tokio::time::timeout(Wait::from_secs(3), async {
        loop {
            app.clock.advance(Duration::milliseconds(50));
            let response = open(app, auth).await;
            if response.status() == 200 {
                return response;
            }
            assert_eq!(response.status(), 429);
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn a_session_has_sixteen_streams_and_disconnecting_releases_a_slot_without_a_job_event() {
    let app = TestApp::start().await;
    let auth = app.admin().await;
    let mut streams = every(&app, &auth).await;
    drop(streams.pop());
    streams.push(after_disconnect(&app, &auth).await);
    assert_eq!(open(&app, &auth).await.status(), 429);
    drop(streams);
    drop(after_disconnect(&app, &auth).await);
    app.stop().await;
}

#[tokio::test]
async fn another_session_has_its_own_stream_slots_and_unauthenticated_opens_take_none() {
    let app = TestApp::start().await;
    let first = app.admin().await;
    let second = app.admin().await;
    let streams = every(&app, &first).await;
    assert_eq!(open(&app, &Auth::email(ACCESS_EMAIL)).await.status(), 401);
    assert_eq!(
        open(
            &app,
            &Auth {
                email: None,
                ..second.clone()
            }
        )
        .await
        .status(),
        401
    );
    let other_streams = every(&app, &second).await;
    drop((streams, other_streams));
    app.stop().await;
}

#[tokio::test]
async fn revocation_and_expiry_close_streams_even_while_the_client_holds_the_response() {
    for expire in [false, true] {
        let app = TestApp::start().await;
        let auth = app.admin().await;
        let mut streams = every(&app, &auth).await;
        if expire {
            app.clock.advance(Duration::days(7));
        } else {
            assert_eq!(
                app.call(Method::POST, "/api/v1/auth/logout", &auth, None)
                    .await
                    .status,
                204
            );
        }
        for stream in &mut streams {
            let end = tokio::time::timeout(Wait::from_secs(3), stream.chunk())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(end, None);
        }
        assert_eq!(open(&app, &auth).await.status(), 401);
        drop(streams);
        app.stop().await;
    }
}
