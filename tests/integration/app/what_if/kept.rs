use super::*;

const EARLY: u64 = 320;

impl Held {
    async fn keep(&self, id: &str, version: u64) -> Reply {
        let path = format!("{REPLAYS}/{id}/what-if/kept");
        let body = Some(json!({"version": version}));
        self.app.call(Method::PUT, &path, &self.ann, body).await
    }
}

#[tokio::test]
async fn the_ten_closest_paths_are_of_the_kept_picture_and_start_where_it_was_drawn() {
    let world = World::new();
    let held = Held::of(&world).await;
    let id = held.opened(Some("candles"), EARLY).await;
    assert_eq!(held.keep(&id, 1).await.status, 404, "nothing is set");
    assert_eq!(held.put(&id, json!({"seed": 417})).await.status, 200);
    let first = held.picture(&id, "spot").await.body;
    let ranked = &first["ranked"];
    assert_eq!(ranked["since_ts"], json!(ends(EARLY) * 1_000));
    assert_eq!(
        (&ranked["closest"], &ranked["one_is_near"]),
        (&json!([]), &Value::Null)
    );
    assert_eq!(ranked["missing"]["closest"], "too_early");
    assert_eq!(first["charts"][0]["ranked"], Value::Null);
    held.go_to(&id, ends(EARLY + 20)).await;
    let state = held.drawn_at(&id, EARLY + 20).await;
    let later = held.picture(&id, "spot,atm_straddle").await.body;
    let ranked = &later["ranked"];
    assert_eq!(ranked["since_ts"], json!(ends(EARLY) * 1_000));
    assert_eq!(ranked["passed"], Value::Null);
    let closest = ranked["closest"].as_array().unwrap();
    let scores: Vec<u64> = closest
        .iter()
        .map(|one| one["score"].as_u64().unwrap())
        .collect();
    assert!(scores.len() == 10 && scores.windows(2).all(|two| two[0] >= two[1]));
    for chart in 0..2 {
        let paths = later["charts"][chart]["ranked"].as_array().unwrap();
        assert_eq!(paths.len(), 10);
        assert!(
            paths
                .iter()
                .all(|path| path.as_array().unwrap().len() == 41)
        );
    }
    let start = &first["charts"][0]["edges"]["lower"][0];
    let paths = later["charts"][0]["ranked"].as_array().unwrap();
    assert!(paths.iter().all(|path| &path[0] == start));
    assert_eq!(held.keep(&id, 1).await.status, 409, "it has been replaced");
    let version = state["version"].as_u64().unwrap();
    let kept = held.keep(&id, version).await;
    let since = ends(EARLY + 20) * 1_000;
    assert_eq!(kept.body, json!({"version": version, "since_ts": since}));
    let anew = held.picture(&id, "spot").await.body["ranked"].clone();
    assert_eq!(
        (&anew["since_ts"], &anew["closest"]),
        (&json!(since), &json!([]))
    );
    held.go_to(&id, ends(EARLY + 5)).await;
    held.drawn_at(&id, EARLY + 5).await;
    let back = held.picture(&id, "spot").await.body["ranked"].clone();
    assert_eq!(back["since_ts"], json!(ends(EARLY + 5) * 1_000));
}
