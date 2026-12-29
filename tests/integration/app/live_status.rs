use crate::app::{Auth, TestApp};
use crate::live_running::write;
use reqwest::Method;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use time::OffsetDateTime;
use time::macros::datetime;

const LONGEST_WAIT: Duration = Duration::from_secs(30);
const STATUS: &str = "/api/v1/live/status";
const CHAIN: &str = "/api/v1/live/chain?underlying=NIFTY";
const NOW: OffsetDateTime = datetime!(2026-10-29 10:00 +05:30);

async fn status(app: &TestApp, auth: &Auth) -> Value {
    let reply = app.call(Method::GET, STATUS, auth, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

async fn until(app: &TestApp, auth: &Auth, state: &str) -> Value {
    let until = Instant::now() + LONGEST_WAIT;
    loop {
        let view = status(app, auth).await;
        if view["state"] == state {
            return view;
        }
        assert!(Instant::now() < until, "never {state}: {view}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_without_a_setting_and_without_the_folder_says_off_and_names_all() {
    let app = TestApp::start_at(NOW, &[]).await;
    let admin = app.admin().await;
    let view = until(&app, &admin, "off").await;
    let names = view["missing_settings"].as_array().unwrap();
    assert_eq!(names.len(), 7);
    assert!(names.contains(&json!("SSP_LIVE_KITE_USER_ID")));
    assert_eq!(view["snapshots"], json!([]));
    let stranger = app.call(Method::GET, STATUS, &Auth::default(), None).await;
    assert_ne!(stranger.status, 200);
    app.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_recorders_file_makes_the_day_live_and_an_unusable_setting_shows_no_value() {
    let running = tempfile::tempdir().unwrap();
    let names = ("2026-10-29", "NIFTY", "2026-11-03");
    let open = datetime!(2026-10-29 09:15 +05:30).unix_timestamp() as u64;
    write(
        running.path(),
        names,
        (open, 90),
        NOW.unix_timestamp() as u64,
    );
    let changes = [
        ("SSP_RUNNING_DIR", running.path().to_str()),
        (
            "SSP_LIVE_TOKEN_URL",
            Some("http://made-up.example.test/token"),
        ),
        ("SSP_LIVE_TOKEN_CF_CLIENT_ID", Some("made-up-id")),
        ("SSP_LIVE_TOKEN_CF_CLIENT_SECRET", Some("made-up-word")),
        ("SSP_LIVE_TOKEN_TOTP_SEED", Some("made-up-seed")),
        ("SSP_LIVE_KITE_API_KEY", Some("made-up-key")),
        ("SSP_LIVE_KITE_USER_ID", Some("made-up-user")),
        ("SSP_INSTRUMENTS_DIR", Some("/made-up")),
    ];
    let app = TestApp::start_at(NOW, &changes).await;
    let admin = app.admin().await;
    let view = until(&app, &admin, "live").await;
    assert_eq!(view["last_price"]["from"], "file");
    assert_eq!(view["reason"], "not_set_up");
    let unusable = json!([
        {"name": "SSP_LIVE_TOKEN_URL", "why": "it does not begin with https://"},
        {"name": "SSP_LIVE_TOKEN_TOTP_SEED", "why": "it is not base32"},
    ]);
    assert_eq!(view["unusable_settings"], unusable);
    assert!(!view.to_string().contains("made-up"), "{view}");
    app.clock.advance(time::Duration::hours(6));
    until(&app, &admin, "closed").await;
    app.stop().await;
}

async fn chain(app: &TestApp, auth: &Auth) -> Value {
    let reply = app.call(Method::GET, CHAIN, auth, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

#[tokio::test(flavor = "multi_thread")]
async fn the_chain_of_now_is_the_newest_second_of_the_recorders_file() {
    let running = tempfile::tempdir().unwrap();
    let names = ("2026-10-29", "NIFTY", "2026-11-03");
    let open = datetime!(2026-10-29 09:15 +05:30);
    let now = open + time::Duration::seconds(92);
    let second = |at: OffsetDateTime| at.unix_timestamp() as u64;
    let changes = [("SSP_RUNNING_DIR", running.path().to_str())];
    let app = TestApp::start_at(now, &changes).await;
    let admin = app.admin().await;
    let empty = json!({"underlying": "NIFTY", "now_ts": second(now) * 1_000, "ts": null, "from": null,
        "expiry": null, "index_paise": null, "vix_x100": null, "at_the_money_paise": null, "strikes": []});
    assert_eq!(chain(&app, &admin).await, empty);
    write(running.path(), names, (second(open), 91), second(now));
    until(&app, &admin, "live").await;
    let opened = json!({"date": "2026-10-29", "underlying": "NIFTY", "source": "live"});
    let path = "/api/v1/replays";
    let reply = app.call(Method::POST, path, &admin, Some(opened)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let last = second(open) + 90;
    let until = Instant::now() + LONGEST_WAIT;
    let view = loop {
        let view = chain(&app, &admin).await;
        if view["ts"] == json!(last * 1_000) {
            break view;
        }
        assert!(Instant::now() < until, "never the newest second: {view}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(
        (&view["from"], &view["expiry"]),
        (&json!("file"), &json!("2026-11-03"))
    );
    assert_eq!(view["index_paise"], 2_455_090);
    assert_eq!(view["at_the_money_paise"], 2_455_000);
    let price = json!({"price_paise": 10_091, "heard_ts": null, "missing": null});
    let row = json!({"strike_paise": 2_455_000, "ce": price, "pe": price});
    assert_eq!(view["strikes"][1], row);
    let stranger = app.call(Method::GET, CHAIN, &Auth::default(), None).await;
    assert_ne!(stranger.status, 200);
    let unknown = "/api/v1/live/chain?underlying=NOBODY";
    let unknown = app.call(Method::GET, unknown, &admin, None).await;
    assert_eq!(unknown.status, 404);
    app.stop().await;
}
