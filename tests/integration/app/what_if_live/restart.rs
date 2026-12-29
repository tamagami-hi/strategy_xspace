use super::*;

const NEXT_MORNING: usize = 22 * 60 + 45;

#[tokio::test(flavor = "multi_thread")]
async fn after_a_restart_the_last_picture_is_drawn_again_and_the_archive_s_day_is_compared() {
    let morning = Morning::at(LATE).await;
    morning.once_held(LATE).await;
    let opened = morning.open(&morning.ann).await;
    let id = opened["replay_id"].as_str().unwrap().to_string();
    let on = (&morning.ann, id.as_str());
    morning.on(Method::PUT, on, "/what-if", json!({})).await;
    morning.go_on(LATE, LATE + 1).await;
    morning.drawn_at(on, LATE + 1).await;
    let of = "/what-if/picture?of=spot,atm_straddle";
    let before = morning.on(Method::GET, on, of, Value::Null).await.body;
    let last = json!(ends(LATE as u64 + 1) * 1_000);
    let stands = |archive: Value| {
        json!([{"underlying": "NIFTY", "date": DAY.to_string(), "minute_ts": last,
            "archive": archive}])
    };
    assert_eq!(morning.status().await["snapshots"], stands(Value::Null));
    let evening = 9 * 60;
    let mut morning = morning.restarted(evening).await;
    for from_the_archive in [false, true] {
        if from_the_archive {
            morning.disk.archive_the_day();
            morning = morning.restarted(evening).await;
        }
        let ann = &morning.ann;
        let opened = morning.open(ann).await;
        assert_eq!(opened["live"]["snapshot"], true);
        let stood = &opened["live"]["what_if"];
        assert_eq!((&stood["minute_ts"], &stood["start_ts"]), (&last, &last));
        let id = opened["replay_id"].as_str().unwrap().to_string();
        let on = (ann, id.as_str());
        let after = morning.on(Method::GET, on, of, Value::Null).await.body;
        assert_eq!(after["charts"], before["charts"], "{from_the_archive}");
        let state = morning.on(Method::GET, on, "", Value::Null).await.body;
        assert_eq!(state["playing"], false);
        assert!(state["ts"].as_u64() > last.as_u64());
        let anew = morning.on(Method::PUT, on, "/what-if", json!({})).await;
        assert_eq!(refused(&anew), is(409, "live_not_open", "closed"));
    }
    let began = Instant::now();
    let archive = loop {
        let snapshots = morning.status().await["snapshots"].take();
        if !snapshots[0]["archive"].is_null() {
            break snapshots[0]["archive"].clone();
        }
        assert!(began.elapsed() < LONG, "{snapshots}");
        tokio::time::sleep(BETWEEN_LOOKS).await;
    };
    let same = &archive["prices"]["same"];
    assert!(same.as_u64().unwrap() > 2 * LATE as u64, "{archive}");
    let prices = json!({"same": same, "within_one_tick": 0, "within_five_ticks": 0,
        "beyond": 0, "on_one_side_only": 0, "largest": null});
    let compared = json!({"minutes_compared": LATE + 1, "minutes_differ": 0, "prices": prices});
    assert_eq!(archive, compared);
    let next_day = morning.restarted(NEXT_MORNING).await;
    let opened = next_day.open(&next_day.ann).await;
    assert_eq!(opened["live"]["snapshot"], true);
    let id = opened["replay_id"].as_str().unwrap().to_string();
    let on = (&next_day.ann, id.as_str());
    let kept = next_day.on(Method::GET, on, of, Value::Null).await.body;
    assert_eq!(kept["charts"], before["charts"]);
    next_day.app.stop().await;
}
