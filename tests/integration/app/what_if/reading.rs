use super::*;

const LATER: usize = 10;

impl Held {
    pub(super) async fn read(&self, id: &str, of: &str) -> Reply {
        let path = format!("{REPLAYS}/{id}/what-if/{of}");
        self.app.call(Method::GET, &path, &self.ann, None).await
    }
}

pub(super) fn at_the(minute: usize) -> u64 {
    ends(LATE + minute as u64) * 1_000
}

fn whole(values: &Value) -> Vec<i64> {
    let values = values.as_array().unwrap().iter();
    values.map(|value| value.as_i64().unwrap()).collect()
}

pub(super) async fn started(world: &World) -> (Held, String) {
    let held = Held::of(world).await;
    let id = held.opened(Some("candles"), LATE).await;
    let set = held.put(&id, json!({"seed": 417})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    (held, id)
}

#[tokio::test]
async fn a_price_of_the_chain_is_the_line_of_the_chart_that_a_press_on_it_adds() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let of = format!("pe:{OPENS_AT}");
    let picture = held.picture(&id, &of).await;
    let chart = &picture.body["charts"][0]["lines"];
    let spot = held.picture(&id, "spot").await.body["charts"][0]["lines"].clone();
    for (line, name) in ["lower", "normal", "upper"].into_iter().enumerate() {
        let ts = at_the(LATER);
        let asked = format!("chain?line={name}&ts={ts}&spread=0&version=1");
        let chain = held.read(&id, &asked).await;
        assert_eq!(chain.status, 200, "{}", chain.text);
        let body = &chain.body;
        assert_eq!((&body["line"], &body["ts"]), (&json!(name), &json!(ts)));
        assert_eq!(body["spot_paise"], spot[line]["values"][LATER]);
        let strikes = body["strikes"].as_array().unwrap();
        let paise = |row: &Value| row["strike_paise"].as_i64().unwrap();
        assert!(
            strikes
                .windows(2)
                .all(|two| paise(&two[0]) < paise(&two[1]))
        );
        let row = strikes.iter().find(|row| paise(row) == OPENS_AT).unwrap();
        assert_eq!(row["pe"]["price_paise"], chart[line]["values"][LATER]);
        assert_eq!(row["pe"]["at_the_start_paise"], chart[line]["values"][0]);
        assert_eq!(row["pe"]["missing"], json!({}));
        let nearest = body["at_the_money_paise"].as_i64().unwrap();
        assert!((nearest - body["spot_paise"].as_i64().unwrap()).abs() <= 5_000);
    }
}

#[tokio::test]
async fn why_a_premium_moved_adds_up_at_every_minute_and_ends_at_the_chart_s_price() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let ts = at_the(LATER);
    for contract in [format!("pe:{OPENS_AT}"), "atm_straddle".to_string()] {
        let asked = format!("reading?line=normal&ts={ts}&contract={contract}&version=1");
        let read = held.read(&id, &asked).await;
        assert_eq!(read.status, 200, "{}", read.text);
        let strike = read.body["strike_paise"].as_i64().unwrap();
        let chart = match contract.as_str() {
            "atm_straddle" => format!("straddle:{strike}"),
            _ => contract.clone(),
        };
        let charts = held.picture(&id, &chart).await;
        let line = whole(&charts.body["charts"][0]["lines"][1]["values"]);
        let (body, why) = (&read.body, &read.body["why"]);
        assert_eq!(
            (&body["contract"], &body["lot_units"]),
            (&json!(contract), &json!(65))
        );
        let from = why["from_paise"].as_i64().unwrap();
        let forces = ["index", "time", "volatility", "smile", "futures_gap"];
        let by = forces.map(|name| whole(&why["by_the_minute"][format!("{name}_paise")]));
        for minute in 0..=LATER {
            let moved: i64 = by.iter().map(|part| part[minute]).sum();
            assert!(
                (from + moved - line[minute]).abs() <= 5,
                "{contract} {minute}"
            );
        }
        let ended = why["to_paise"].as_i64().unwrap();
        assert!((ended - line[LATER]).abs() <= 5);
        let (time, taken) = (&body["time"], why["time_paise"].as_i64().unwrap());
        assert_eq!(time["part_so_far"]["normal"], json!(-taken));
        let price = time["price_paise"].as_i64().unwrap();
        let parts = ["worth_now_paise", "time_value_paise"].map(|name| time[name].as_i64());
        assert_eq!(parts.into_iter().sum::<Option<i64>>(), Some(price));
        let still = whole(&time["if_nothing_moves"]);
        assert!(still.len() == LEFT && still[0] == price);
        assert!(still.windows(2).all(|two| two[0] >= two[1]), "{still:?}");
        let points = body["smile"]["there"].as_array().unwrap();
        assert!(points.len() > 5, "{points:?}");
        assert_eq!(body["table"]["volatility_times"][1], 1.0);
        let as_it_is = body["table"]["paise"][1][5].as_i64().unwrap();
        assert!((as_it_is - line[LATER]).abs() <= 5, "{as_it_is}");
        assert!(body["priced_in"]["times"].as_f64().unwrap() > 0.0);
    }
}

#[tokio::test]
async fn time_takes_a_premium_by_each_horizon_and_the_greeks_stand_on_every_line() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let asked = format!(
        "reading?line=lower&ts={}&contract=pe:{OPENS_AT}",
        at_the(LATER)
    );
    let read = held.read(&id, &asked).await;
    let time = &read.body["time"];
    let takes = time["takes"].as_array().unwrap();
    let by: Vec<&str> = takes
        .iter()
        .map(|take| take["by"].as_str().unwrap())
        .collect();
    assert_eq!(by, ["close", "next_morning", "expiry"]);
    let taken: Vec<i64> = takes
        .iter()
        .map(|take| take["paise"].as_i64().unwrap())
        .collect();
    assert!(
        taken.windows(2).all(|two| 0 < two[0] && two[0] < two[1]),
        "{taken:?}"
    );
    let all = time["time_value_paise"].as_i64().unwrap();
    assert!((taken[2] - all).abs() <= 10, "{taken:?} of {all}");
    let good = &time["makes_good"][0];
    assert_eq!(good["up_paise"], Value::Null);
    assert!(good["down_paise"].as_i64().unwrap() < 0);
    assert_eq!(time["missing"]["makes_good.up"], "no_such_move");
    let next = &time["missing"]["makes_good.next_morning"];
    assert_eq!(next, "not_measured_so_far_ahead");
    let greeks = &read.body["greeks"];
    let delta = |greeks: &Value| greeks["delta"].as_f64().unwrap();
    let lines = &greeks["lines"];
    assert!(delta(&lines["lower"]) < delta(&lines["normal"]));
    assert!(delta(&lines["normal"]) < delta(&lines["upper"]));
    let now = &greeks["picture"];
    assert!(-1.0 < delta(now) && delta(now) < 0.0);
    assert!(now["theta_next_hour_paise"].as_i64().unwrap() < 0);
    assert!(now["one_strike_down_paise"].as_i64().unwrap() > 0);
    assert_eq!(now["missing"]["with_the_smile"], "prices_not_passed");
    let theta = |greeks: &Value| greeks["theta_next_hour_paise"].as_i64().unwrap();
    let first = format!("reading?line=lower&ts={}&contract=pe:{OPENS_AT}", at_the(0));
    let at_the_start = held.read(&id, &first).await.body;
    let same = [&at_the_start["greeks"]["lines"]["lower"], now].map(theta);
    assert!((same[0] - same[1]).abs() <= 5, "{same:?}");
    for name in ["lower", "normal", "upper"] {
        assert!(theta(&lines[name]) < 0, "{name}");
    }
    assert_eq!(
        at_the_start["priced_in"], read.body["priced_in"],
        "the whole line's"
    );
    let ends = |body: &Value| whole(&body["range"]["by_the_rule_s_range_paise"]);
    let there = read.body["why"]["to_paise"].as_i64().unwrap();
    let ranged = ends(&read.body);
    assert!(ranged[0] < ranged[1], "{ranged:?}");
    assert!(
        ranged[0] <= there + 5 && there <= ranged[1] + 5,
        "{ranged:?} {there}"
    );
    assert_eq!(lines["real"], Value::Null);
}

#[tokio::test]
async fn the_real_line_is_what_traded_up_to_the_replay_s_second_and_no_further() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let (now, later) = (at_the(0), at_the(1));
    let of = format!("contract=pe:{OPENS_AT}");
    let chain = held.read(&id, &format!("chain?line=real&ts={now}")).await;
    let body = &chain.body;
    let level = (levels(DAY)[LATE as usize] + 2) / 5 * 5;
    assert_eq!(
        (&body["line"], &body["spot_paise"]),
        (&json!("real"), &json!(level))
    );
    let strikes = body["strikes"].as_array().unwrap();
    assert!(strikes.len() > 5);
    let same = |leg: &Value| leg["price_paise"] == leg["at_the_start_paise"];
    assert!(
        strikes
            .iter()
            .all(|row| same(&row["ce"]) && same(&row["pe"]))
    );
    let read = held
        .read(&id, &format!("reading?line=real&ts={now}&{of}"))
        .await;
    let (body, why) = (&read.body, &read.body["why"]);
    assert_eq!(
        (&why["index_paise"], &why["left_over_paise"]),
        (&json!(0), &json!(0))
    );
    assert_eq!(body["time"]["part_so_far"]["real"], 0);
    assert_eq!(body["greeks"]["lines"]["real"], body["greeks"]["picture"]);
    assert_eq!(body["smile"]["start"], body["smile"]["there"]);
    assert_eq!(body["missing"]["range"], "it_traded");
    let chain = held.read(&id, &format!("chain?line=real&ts={later}")).await;
    assert_eq!((chain.status, &chain.body["strikes"]), (200, &json!([])));
    assert_eq!(chain.body["missing"]["strikes"], "not_reached_yet");
    let read = held
        .read(&id, &format!("reading?line=real&ts={later}&{of}"))
        .await;
    let body = &read.body;
    for part in ["why", "smile", "priced_in", "table"] {
        assert_eq!(
            (&body[part], &body["missing"][part]),
            (&Value::Null, &json!("not_reached_yet"))
        );
    }
    assert_eq!(body["greeks"]["missing"]["lines.real"], "not_reached_yet");
    assert_eq!(
        body["time"]["missing"]["part_so_far.real"],
        "not_reached_yet"
    );
}

#[tokio::test]
async fn after_a_fast_fall_the_put_s_peak_is_told_and_what_no_test_has_judged_is_held_back() {
    let world = World::new();
    let mut fallen = levels(DAY);
    for (minute, level) in fallen.iter_mut().enumerate() {
        let fell = 6_000 * (minute as i64 - 319).clamp(0, 8);
        *level = OPENS_AT + (*level - OPENS_AT) / 4 - fell;
    }
    write_chain(&world.candles(), &fallen);
    let nifty = ("NIFTY", "NSE:NIFTY50-INDEX");
    write_index(&world.candles(), nifty, DAY, &fallen[..=WHOLE]);
    let (held, id) = started(&world).await;
    let ts = at_the(LATER);
    let of = |contract: &str| format!("reading?line=normal&ts={ts}&contract={contract}");
    let put = held
        .read(&id, &of(&format!("pe:{}", OPENS_AT - 40_000)))
        .await;
    let peak = &put.body["peak"];
    assert_eq!(peak["way"], "fall", "{}", put.text);
    let highest = peak["highest"]["ts"].as_u64().unwrap();
    assert!((ends(320) * 1_000..=ends(LATE) * 1_000).contains(&highest));
    assert_eq!(peak["level_to_see_it_again_paise"], Value::Null);
    assert_eq!(peak["worth_at_the_peak_s_level"], Value::Null);
    for name in ["level_to_see_it_again", "worth_at_the_peak_s_level"] {
        assert_eq!(peak["missing"][name], "peak_not_judged_yet");
    }
    let call = held.read(&id, &of(&format!("ce:{OPENS_AT}"))).await;
    assert_eq!(call.body["peak"], Value::Null);
    assert_eq!(call.body["missing"]["peak"], "no_fast_move");
}

#[tokio::test]
async fn a_reading_names_what_is_not_built_yet_and_refuses_what_is_not_of_the_picture() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let (ts, of) = (at_the(LATER), format!("contract=pe:{OPENS_AT}"));
    let read = held
        .read(&id, &format!("reading?line=normal&ts={ts}&{of}"))
        .await;
    let mut found = Vec::new();
    unbuilt(&read.body, "reading", &mut found);
    assert_eq!(found, Vec::<String>::new());
    let straddle = format!("reading?line=normal&ts={ts}&contract=atm_straddle");
    let straddle = held.read(&id, &straddle).await;
    assert_eq!(straddle.body["smile"], read.body["smile"]);
    let good = &straddle.body["time"]["makes_good"][0];
    let moves = [&good["up_paise"], &good["down_paise"]].map(|paise| paise.as_i64().unwrap());
    assert!(moves[0] > 0 && moves[1] < 0, "{good}");
    let (half, after) = (ts + 30_000, at_the(LEFT));
    for asked in [
        format!("chain?line=middle&ts={ts}"),
        format!("chain?line=normal&ts={half}"),
        format!("chain?line=normal&ts={after}"),
        format!("chain?line=normal&ts={}", ts - at_the(0)),
        format!("reading?line=normal&ts={ts}&contract=pe:2500001"),
        format!("reading?line=normal&ts={ts}&contract=gamma"),
        format!("reading?line=normal&ts={ts}"),
    ] {
        assert_eq!(held.read(&id, &asked).await.status, 400, "{asked}");
    }
    let moved = format!("chain?line=normal&ts={ts}&version=9");
    let moved = held.read(&id, &moved).await;
    assert_eq!(
        (moved.status, refused_for(&moved).1),
        (409, "what_if_moved".to_string())
    );
    for of in ["chain?", &format!("reading?{of}&")] {
        let path = format!("{REPLAYS}/{id}/what-if/{of}line=normal&ts={ts}");
        let other = held.app.call(Method::GET, &path, &held.bob, None).await;
        assert_eq!(other.status, 404, "{path}");
    }
}
