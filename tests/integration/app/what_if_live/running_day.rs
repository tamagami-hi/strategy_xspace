use super::*;
use crate::replays::scans_seen;

const OFFER: &str = "/api/v1/what-if/offer?underlying=NIFTY";

#[tokio::test(flavor = "multi_thread")]
async fn on_the_day_of_the_expiry_the_day_before_is_lent_and_the_running_day_is_drawn() {
    let disk = Disk::running(EXPIRY, EXPIRY);
    let morning = Morning::over(disk, LATE, &format!("{ENTERED}{HOLIDAY}")).await;
    let held = morning.once_held(LATE).await;
    assert_eq!(held["expiry"], json!(EXPIRY.to_string()));
    let id = morning.open(&morning.ann).await["replay_id"].clone();
    let on = (&morning.ann, id.as_str().unwrap());
    let set = morning.on(Method::PUT, on, "/what-if", json!({})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    let of = "/what-if/picture?of=spot,atm_straddle";
    let drawn = morning.on(Method::GET, on, of, Value::Null).await;
    assert_eq!(drawn.status, 200, "{}", drawn.text);
    assert_eq!(drawn.body["charts"].as_array().unwrap().len(), 2);
    let now = json!(ends_on(EXPIRY, LATE as u64) * 1_000);
    assert_eq!(set.body["minute_ts"], now);
    assert_eq!(
        morning.status().await["underlyings"][0]["refused"],
        Value::Null
    );
    morning.app.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn once_it_is_archived_the_day_that_ran_live_is_started_like_any_past_one() {
    let morning = Morning::at(LATE).await;
    morning.disk.record_until(LATE);
    morning.disk.archive_the_day();
    let morning = morning.restarted(9 * 60).await;
    scans_seen(&morning.app).await;
    let ann = &morning.ann;
    let past = json!({"date": DAY.to_string(), "underlying": "NIFTY"});
    let opened = morning.post(ann, past).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    let on = (ann, opened.body["replay_id"].as_str().unwrap());
    let seek = json!({"action": "seek", "ts": ends(LATE as u64) * 1_000});
    let moved = morning.on(Method::POST, on, "/control", seek).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    let set = morning.on(Method::PUT, on, "/what-if", json!({})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    assert_eq!(set.body["minute_ts"], json!(ends(LATE as u64) * 1_000));
    let offer = morning.app.call(Method::GET, OFFER, ann, None).await.body;
    let open = json!([DAY.to_string()]);
    assert_eq!(
        (&offer["refused"], &offer["days"]["seconds"]),
        (&json!([]), &open)
    );
    morning.app.stop().await;
}
