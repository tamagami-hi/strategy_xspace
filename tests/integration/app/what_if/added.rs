use super::*;

fn values(line: &Value) -> Vec<i64> {
    let values = line["values"].as_array().unwrap().iter();
    values.map(|value| value.as_i64().unwrap()).collect()
}

async fn opened(world: &World) -> (Held, String) {
    let held = Held::of(world).await;
    let id = held.opened(Some("candles"), LATE).await;
    (held, id)
}

#[tokio::test]
async fn an_added_line_ends_where_it_is_asked_to_and_is_read_like_the_three() {
    let world = World::new();
    let (held, id) = opened(&world).await;
    let line = json!({"kind": "move", "percent": 1.5});
    let set = held.put(&id, json!({"seed": 417, "line": line})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    let warned = set.body["warnings"].as_array().unwrap();
    assert_eq!(set.body["line_reached_by_paths"], 0);
    assert!(warned.contains(&json!("line_is_pushed")), "{warned:?}");
    let of = format!("spot,pe:{OPENS_AT},atm_straddle");
    let picture = held.picture(&id, &of).await;
    let [spot, put] = [0, 1].map(|chart| picture.body["charts"][chart]["lines"][3].clone());
    assert_eq!(
        (&spot["line"], &put["line"]),
        (&json!("added"), &json!("added"))
    );
    let tables = picture.body["charts"][0]["tables"].as_array().unwrap();
    let named: Vec<&Value> = tables.iter().map(|table| &table["line"]).collect();
    assert_eq!(named, ["lower", "normal", "upper", "added"]);
    let (spot, put) = (values(&spot), values(&put));
    let figures = &tables[3];
    assert_eq!(figures["start_paise"], json!(spot[0]));
    assert_eq!(figures["close_paise"], json!(spot[LEFT - 1]));
    assert_eq!(figures["highest"]["paise"], json!(spot.iter().max()));
    assert!(figures["straddle"]["close_paise"].is_i64(), "{figures}");
    assert_eq!((spot.len(), put.len()), (LEFT, LEFT));
    let wanted = levels(DAY)[LATE as usize] as f64 * 1.015;
    assert!(
        (spot[LEFT - 1] as f64 - wanted).abs() < 10.0,
        "{spot:?} {wanted}"
    );
    let ts = ends(LATE + 10) * 1_000;
    let path = format!("{REPLAYS}/{id}/what-if");
    let chain = format!("{path}/chain?line=added&ts={ts}");
    let chain = held.app.call(Method::GET, &chain, &held.ann, None).await;
    assert_eq!(chain.body["spot_paise"], json!(spot[10]), "{}", chain.text);
    let read = format!("{path}/reading?line=added&ts={ts}&contract=pe:{OPENS_AT}");
    let read = held.app.call(Method::GET, &read, &held.ann, None).await;
    let to = read.body["why"]["to_paise"].as_i64().unwrap();
    assert!((to - put[10]).abs() <= 5, "{to} {put:?}");
    let greeks = &read.body["greeks"]["lines"]["added"];
    assert_eq!(greeks["price_paise"], json!(put[10]));
    assert!(read.body["time"]["part_so_far"]["added"].is_i64());
}

#[tokio::test]
async fn a_line_that_cannot_be_drawn_is_refused_and_the_what_if_before_goes_on() {
    let world = World::new();
    let (held, id) = opened(&world).await;
    let far = json!({"kind": "move", "percent": 60.0});
    let refused = held.put(&id, json!({"seed": 9, "line": far})).await;
    assert_eq!(
        refused_for(&refused).2,
        "line_out_of_reach",
        "{}",
        refused.text
    );
    assert_eq!(held.picture(&id, "spot").await.status, 404);
    assert_eq!(held.put(&id, json!({"seed": 417})).await.status, 200);
    held.go_to(&id, ends(LATE + 1)).await;
    held.drawn_at(&id, LATE + 1).await;
    let picture = || async {
        let mut read = held.picture(&id, "spot").await.body;
        read.as_object_mut().unwrap().remove("version");
        read
    };
    let before = picture().await;
    let day = |date: &str| json!({"kind": "day", "date": date, "sized": true, "gap": false});
    for (line, reason) in [
        (day("2024-06-04"), "locked"),
        (day(&DAY.to_string()), "day_after_the_start"),
        (day("2019-01-01"), "unread"),
        (far, "line_out_of_reach"),
    ] {
        let refused = held.put(&id, json!({"seed": 9, "line": line})).await;
        assert_eq!(
            (refused.status, refused_for(&refused).2.as_str()),
            (422, reason)
        );
        assert_eq!(picture().await, before, "{reason}");
    }
}

#[tokio::test]
async fn a_target_whose_minute_has_passed_leaves_the_picture_with_its_reason() {
    let world = World::new();
    let (held, id) = opened(&world).await;
    let level = levels(DAY)[LATE as usize] / 5 * 5 + 1_000;
    let at_ts = ends(LATE + 2) * 1_000;
    let line = json!({"kind": "target", "level_paise": level, "at_ts": at_ts});
    let set = held.put(&id, json!({"seed": 417, "line": line})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    assert!(set.body["line_reached_by_paths"].as_u64().is_some());
    let picture = held.picture(&id, "spot").await;
    let added = values(&picture.body["charts"][0]["lines"][3]);
    assert!((added[2] - level).abs() <= 5, "{added:?} {level}");
    held.go_to(&id, ends(LATE + 2)).await;
    held.drawn_at(&id, LATE + 2).await;
    let chart = held.picture(&id, "spot").await.body["charts"][0].clone();
    assert_eq!(chart["lines"][3], Value::Null);
    assert_eq!(chart["missing"]["lines.added"], "line_out_of_reach");
}

#[tokio::test]
async fn a_past_day_as_the_line_is_named_in_the_warnings() {
    let world = World::new();
    let (held, id) = opened(&world).await;
    let line = json!({"kind": "day", "date": "2026-08-20", "sized": true, "gap": false});
    let set = held.put(&id, json!({"seed": 417, "line": line})).await;
    assert_eq!(
        (set.status, &set.body["line"]),
        (200, &line),
        "{}",
        set.text
    );
    assert_eq!(set.body["line_reached_by_paths"], Value::Null);
    let warned = set.body["warnings"].as_array().unwrap();
    assert!(warned.contains(&json!("named_day")), "{warned:?}");
}
