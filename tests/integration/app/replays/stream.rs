use super::*;

#[tokio::test]
async fn at_sixty_times_the_stream_sends_at_most_three_states_a_second_and_loses_no_point() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let heard = listen(&app, &admin, &id).await;
    until(&heard, "state", 1).await;
    control(&app, &admin, &id, json!({"action": "speed", "speed": 60})).await;
    control(&app, &admin, &id, json!({"action": "play"})).await;
    until(&heard, "state", 3).await;
    let controlled = heard.named("state").len();
    run_clock(&app, 60, Duration::milliseconds(50)).await;
    let states = heard.named("state");
    let sent = states.len() - controlled;
    assert!((6..=9).contains(&sent), "{sent} states in 3 s");
    let seconds = grid_of(date!(2026 - 08 - 27));
    let last = seconds[seconds.len() - 1] * 1_000;
    let shown: Vec<u64> = states
        .iter()
        .map(|state| state["ts"].as_u64().unwrap())
        .collect();
    assert!(shown.windows(2).all(|pair| pair[0] <= pair[1]), "{shown:?}");
    assert!(shown.iter().all(|ts| *ts <= last), "{shown:?}");
    assert!(
        states
            .iter()
            .all(|state| state.get("chart_points").is_none())
    );
    heard.hang_up();
    app.stop().await;
}

#[tokio::test]
async fn the_stream_says_each_gap_it_crosses_and_ends_on_the_last_second() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let heard = listen(&app, &admin, &id).await;
    until(&heard, "state", 1).await;
    let seconds = grid_of(date!(2026 - 08 - 27));
    let last = seconds[seconds.len() - 1] * 1_000;
    let moved = control(&app, &admin, &id, json!({"action": "seek", "ts": last})).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    until(&heard, "end", 1).await;
    assert!(heard.named("end")[0].get("summary").is_some());
    let gaps = seconds
        .windows(2)
        .filter(|pair| pair[1] > pair[0] + 1)
        .count();
    assert!(gaps > 0);
    assert_eq!(heard.rows("gap", "gaps").len(), gaps);
    let first = seconds
        .windows(2)
        .find(|pair| pair[1] > pair[0] + 1)
        .unwrap();
    assert_eq!(
        heard.rows("gap", "gaps")[0],
        json!({"from_ts": (first[0] + 1) * 1_000, "to_ts": (first[1] - 1) * 1_000})
    );
    heard.hang_up();
    app.stop().await;
}

#[tokio::test]
async fn closing_a_replay_ends_its_streams() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let mut heard = listen(&app, &admin, &id).await;
    until(&heard, "state", 1).await;
    let path = format!("{REPLAYS}/{id}");
    let closed = app.call(Method::DELETE, &path, &admin, None).await;
    assert_eq!(closed.status, 204, "{}", closed.text);
    heard.ended().await;
    app.stop().await;
}

#[tokio::test]
async fn seeking_back_starts_the_chart_again_and_ends_again() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let heard = listen(&app, &admin, &id).await;
    until(&heard, "state", 1).await;
    let seconds = grid_of(date!(2026 - 08 - 27));
    let (first, last) = (seconds[0] * 1_000, seconds[seconds.len() - 1] * 1_000);
    control(&app, &admin, &id, json!({"action": "seek", "ts": last})).await;
    until(&heard, "end", 1).await;
    let back = control(&app, &admin, &id, json!({"action": "seek", "ts": first})).await;
    assert_eq!(back.body["state"]["ts"], json!(first));
    assert!(back.body["state"].get("chart_points").is_none());
    control(&app, &admin, &id, json!({"action": "seek", "ts": last})).await;
    until(&heard, "end", 2).await;
    heard.hang_up();
    app.stop().await;
}
