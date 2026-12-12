use super::alerts::{add_alert, added, alerts_of, seek};
use super::book::{option, order};
use super::{REPLAYS, control, run_clock};
use crate::app::TestApp;
use crate::archive::{PRICED_DAY, archive_copy, write_moving_day};
use crate::store_jobs::settled;
use reqwest::Method;
use serde_json::{Value, json};
use time::Duration;

const EXPIRY: &str = "2026-11-03";
const STRIKE: i64 = 2_455_000;
const RATE: &str = "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
     select '2026-01-01', 55000000, id, now() from users where role = 'admin' limit 1";
const FORWARDS: [f64; 6] = [
    24_557.06, 24_567.06, 24_577.06, 24_587.06, 24_597.06, 24_607.06,
];

fn fired_of(alerts: &[Value], alert: u64) -> (Option<u64>, Value) {
    let found = alerts.iter().find(|one| one["id"] == alert).unwrap();
    (found["fired_ts"].as_u64(), found.clone())
}

#[tokio::test]
async fn a_delta_alert_and_an_underlying_alert_each_fire_at_their_first_crossing() {
    let archive = archive_copy();
    let seconds = write_moving_day(archive.path(), &FORWARDS);
    let root = archive.path().to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    settled(&app).await;
    sqlx::query(RATE).execute(&app.pool).await.unwrap();
    let body = json!({"date": PRICED_DAY.to_string(), "underlying": "NIFTY"});
    let opened = app.call(Method::POST, REPLAYS, &admin, Some(body)).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    let id = opened.body["replay_id"].as_str().unwrap().to_string();
    let bought = order(&app, &admin, &id, option("CE", EXPIRY, STRIKE, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    let (first, last) = (seconds[0].0, seconds[seconds.len() - 1].0);
    seek(&app, &admin, &id, last).await;
    let mut deltas = Vec::new();
    for (second, _) in &seconds {
        let path = format!("{REPLAYS}/{id}/payoff?ts={}", second * 1_000);
        let payoff = app.call(Method::GET, &path, &admin, None).await;
        assert_eq!(payoff.status, 200, "{}", payoff.text);
        let delta = payoff.body["greeks"]["delta"].as_f64();
        deltas.push(delta.unwrap_or_else(|| panic!("{}", payoff.text)));
    }
    assert!(
        deltas.windows(2).all(|pair| pair[1] > pair[0]),
        "{deltas:?}"
    );
    seek(&app, &admin, &id, first).await;
    let level = (deltas[1] + deltas[2]) / 2.0;
    let delta =
        added(&add_alert(&app, &admin, &id, json!({"kind": "delta", "level": level})).await);
    let rising = seconds[3].1;
    let up = json!({"kind": "underlying", "level_paise": rising});
    let up = added(&add_alert(&app, &admin, &id, up).await);
    let falling = seconds[0].1 - 1;
    let down = json!({"kind": "underlying", "level_paise": falling});
    let down = added(&add_alert(&app, &admin, &id, down).await);
    let set = alerts_of(&app, &admin, &id).await;
    assert_eq!(fired_of(&set, delta).1["watching"], "rising", "{set:?}");
    assert_eq!(fired_of(&set, up).1["watching"], "rising", "{set:?}");
    assert_eq!(fired_of(&set, down).1["watching"], "falling", "{set:?}");
    control(&app, &admin, &id, json!({"action": "speed", "speed": 10})).await;
    control(&app, &admin, &id, json!({"action": "play"})).await;
    run_clock(&app, 4, Duration::milliseconds(500)).await;
    let alerts = alerts_of(&app, &admin, &id).await;
    let (delta_at, delta_alert) = fired_of(&alerts, delta);
    assert_eq!(delta_at, Some(seconds[2].0 * 1_000), "{alerts:?}");
    let fired_delta = delta_alert["fired_delta"].as_f64().unwrap();
    assert!(
        (fired_delta - deltas[2]).abs() < 1e-9,
        "{fired_delta} {deltas:?}"
    );
    let (up_at, up_alert) = fired_of(&alerts, up);
    assert_eq!(up_at, Some(seconds[3].0 * 1_000), "{alerts:?}");
    assert_eq!(up_alert["fired_paise"], rising, "{alerts:?}");
    assert_eq!(fired_of(&alerts, down).0, None, "{alerts:?}");
    app.stop().await;
}
