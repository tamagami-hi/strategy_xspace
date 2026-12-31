use super::*;
use crate::replays::scans_seen;
use crate::whatif_days::LATER;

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

#[tokio::test(flavor = "multi_thread")]
async fn after_their_close_the_days_that_ran_live_are_offered_and_drawn_both_ways() {
    let disk = Disk::of(LATER[4].0, Arc::new(World::after_the_lock()));
    let archived = disk.world.archive().join("INDICES/NIFTY");
    for file in std::fs::read_dir(archived).unwrap() {
        let path = file.unwrap().path();
        let to = disk.at("archive/INDICES/NIFTY");
        std::fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
    }
    let holidays = format!(
        "{ENTERED}{HOLIDAY}{}",
        HOLIDAY.replace("2026-12-25", "2027-01-26")
    );
    let morning = Morning::on_disk(disk, 9 * 60, &holidays).await;
    scans_seen(&morning.app).await;
    let ann = &morning.ann;
    let offer = morning.app.call(Method::GET, OFFER, ann, None).await.body;
    let listed = json!(LATER.map(|(date, _)| date.to_string()));
    for source in ["minutes", "seconds"] {
        let open = offer["days"][source].as_array().unwrap();
        let open = open.iter().filter(|day| day.as_str() > Some("2026-12-24"));
        assert_eq!(json!(open.collect::<Vec<&Value>>()), listed, "{source}");
    }
    let locked = offer["refused"].as_array().unwrap().iter();
    let locked = locked.filter(|day| day["reason"] == "locked");
    let locked: Vec<&Value> = locked.map(|day| &day["day"]).collect();
    let shut = ["2026-12-18", "2026-12-21", "2026-12-23", "2026-12-24"];
    assert_eq!(json!(locked), json!(shut));
    for (date, _) in LATER {
        for source in ["candles", "archive"] {
            let past = json!({"date": date.to_string(), "underlying": "NIFTY", "source": source});
            let opened = morning.post(ann, past).await;
            assert_eq!(opened.status, 201, "{date} {source}: {}", opened.text);
            let on = (ann, opened.body["replay_id"].as_str().unwrap());
            let ts = json!(ends_on(date, LATE as u64) * 1_000);
            let seek = json!({"action": "seek", "ts": ts});
            morning.on(Method::POST, on, "/control", seek).await;
            let set = morning.on(Method::PUT, on, "/what-if", json!({})).await;
            assert_eq!(set.status, 200, "{date} {source}: {}", set.text);
            assert_eq!(set.body["minute_ts"], ts);
        }
    }
    morning.app.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_live_start_in_the_first_five_minutes_is_too_early_and_the_fifth_is_drawn() {
    let morning = Morning::at(0).await;
    let ann = &morning.ann;
    let opened = morning.open(ann).await;
    let on = (ann, opened["replay_id"].as_str().unwrap());
    let too_early = is(422, "what_if_refused", "too_early");
    let set = morning.on(Method::PUT, on, "/what-if", json!({})).await;
    assert_eq!(refused(&set), too_early);
    morning.go_on(0, 4).await;
    morning.once_held(4).await;
    let set = morning.on(Method::PUT, on, "/what-if", json!({})).await;
    assert_eq!(refused(&set), too_early);
    assert!(set.text.contains("09:20"), "{}", set.text);
    morning.go_on(4, 5).await;
    morning.once_held(5).await;
    let set = morning.on(Method::PUT, on, "/what-if", json!({})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    assert_eq!(set.body["minute_ts"], json!(ends_on(DAY, 5) * 1_000));
    morning.app.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_table_follows_every_price_that_comes_in_between_two_pictures() {
    let morning = Morning::at(LATE).await;
    morning.once_held(LATE).await;
    let ann = &morning.ann;
    let id = morning.open(ann).await["replay_id"].clone();
    let on = (ann, id.as_str().unwrap());
    let set = morning.on(Method::PUT, on, "/what-if", json!({})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    let strike = set.body["strikes"]["at_the_money_paise"].as_i64().unwrap();
    let of = format!("/what-if/table?contract=straddle:{strike}");
    let read = async |path: String| {
        let read = morning.on(Method::GET, on, &path, Value::Null).await;
        assert_eq!(read.status, 200, "{path}: {}", read.text);
        read.body
    };
    let still = read(of.clone()).await;
    morning.disk.record_frames_after(LATE, 1);
    let mut looks = Looks::begun();
    let moved = loop {
        let table = read(format!("{of}&live=true")).await;
        if table["now"]["ts"] != still["now"]["ts"] {
            break table;
        }
        looks.wait(table["now"].clone()).await;
    };
    let path = "/api/v1/live/chain?underlying=NIFTY";
    let chain = morning.app.call(Method::GET, path, ann, None).await.body;
    let mut strikes = chain["strikes"].as_array().unwrap().iter();
    let row = strikes.find(|row| row["strike_paise"] == json!(strike));
    let price = |side: &str| row.unwrap()[side]["price_paise"].as_i64().unwrap();
    let now = &moved["now"];
    assert_eq!(
        (&now["ts"], &now["index_paise"]),
        (&chain["ts"], &chain["index_paise"])
    );
    assert_eq!(now["price_paise"], json!(price("ce") + price("pe")));
    assert_eq!(now["price_is"], "traded");
    for name in ["version", "minute_ts"] {
        assert_eq!(moved[name], still[name], "{name}");
    }
    let quarter = |table: &Value| table["rows"][1]["ts"].as_u64().unwrap();
    let later = now["ts"].as_u64().unwrap() + 15 * 60 * 1_000;
    assert_eq!(quarter(&moved), later);
    let again = read(of.clone()).await;
    assert_eq!(again["now"], still["now"], "only where it is asked for");
    let typed = read(format!("{of}&live=true&price=30000")).await;
    assert_eq!(typed["now"]["price_is"], "typed");
    assert_eq!(typed["now"]["ts"], now["ts"]);
    morning.app.stop().await;
}
