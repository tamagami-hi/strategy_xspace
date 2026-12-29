use super::*;
use crate::whatif_shares::{TESTED, write_offered, write_shares};
use crate::whatif_world::dates_to;

const EARLY: u64 = 290;
const AN_HOUR: u64 = 60;

fn world() -> World {
    let world = World::new();
    let dates = dates_to(DAY);
    write_shares(&world, &dates[..dates.len() - 1]);
    write_offered(&world, [&TESTED, &TESTED[..1]]);
    world
}

async fn started(world: &World, minute: u64) -> (Held, String) {
    let held = Held::of(world).await;
    let id = held.opened(Some("candles"), minute).await;
    let set = held.put(&id, json!({"seed": 417})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    (held, id)
}

fn whole(values: &Value) -> Vec<i64> {
    let values = values.as_array().unwrap().iter();
    values.map(|value| value.as_i64().unwrap()).collect()
}

async fn offers_shares(held: &Held) -> Value {
    let offer = "/api/v1/what-if/offer?underlying=NIFTY";
    let offer = held.app.call(Method::GET, offer, &held.ann, None).await;
    offer.body["shares"].clone()
}

#[tokio::test]
async fn a_share_s_move_is_answered_over_the_next_hour_beside_the_paths_as_they_are() {
    let world = world();
    let (held, id) = started(&world, EARLY).await;
    assert_eq!(offers_shares(&held).await, json!(true));
    let alone = held.read(&id, "share").await;
    assert_eq!(alone.status, 200, "{}", alone.text);
    assert_eq!(alone.body["asked"], Value::Null);
    let now = ends(EARLY) * 1_000;
    assert_eq!(alone.body["minute_ts"], json!(now));
    assert_eq!(alone.body["ends_ts"], json!(now + AN_HOUR * 60_000));
    let movers = alone.body["movers"].as_array().unwrap();
    let told = |name: &str| movers.iter().map(|of| of[name].clone()).collect::<Vec<_>>();
    assert_eq!(told("of"), ["HDFCBANK", "RELIANCE", "ICICIBANK", "banks"]);
    assert_eq!(told("weight_percent"), [10.0, 9.0, 5.0, 15.0]);
    let refused = [
        json!(null),
        json!("no_prices"),
        json!(null),
        json!("not_tested"),
    ];
    assert_eq!(told("refused"), refused);
    let furthest = movers[0]["furthest_percent"].as_f64().unwrap();
    let usual = movers[0]["usual_hour_percent"].as_f64().unwrap();
    assert!((furthest / usual - 4.0).abs() < 0.3, "{furthest} {usual}");

    let spot = held.picture(&id, "spot").await.body["charts"][0].clone();
    let begins = &spot["lines"][0]["values"][0];
    let mut middles = Vec::new();
    for percent in [-usual, usual] {
        let asked = format!("share?of=HDFCBANK&percent={percent:.2}&version=1");
        let answer = held.read(&id, &asked).await;
        assert_eq!(answer.status, 200, "{}", answer.text);
        let asked = &answer.body["asked"];
        assert_eq!(
            (&asked["missing"], &asked["of_paths"]),
            (&json!(null), &json!(2_000))
        );
        assert!(asked["paths"].as_u64().unwrap() > 1_000);
        assert!((asked["usual_hours"].as_f64().unwrap().abs() - 1.0).abs() < 0.1);
        let own = asked["alone_percent"].as_f64().unwrap();
        assert!((own - percent / 10.0).abs() < 0.02, "{own} {percent}");
        let levels = &asked["levels"];
        let minutes = levels["minutes"].as_array().unwrap();
        assert_eq!((minutes.len(), &minutes[60]), (61, &answer.body["ends_ts"]));
        let lines = ["p5", "p25", "p50", "p75", "p95"].map(|name| whole(&levels[name]));
        assert!(lines.iter().all(|line| json!(line[0]) == *begins));
        assert!(lines.windows(2).all(|two| two[0][60] < two[1][60]));
        let without = ["p5", "p95"].map(|name| asked["without"][name].as_i64().unwrap());
        assert!(
            lines[4][60] - lines[0][60] < without[1] - without[0],
            "{asked}"
        );
        middles.push(lines[2][60]);
    }
    assert!(middles[0] < middles[1], "{middles:?}");

    let beyond = format!("share?of=HDFCBANK&percent=-{:.2}", furthest + 0.01);
    let beyond = held.read(&id, &beyond).await.body["asked"].clone();
    assert_eq!(beyond["missing"], "beyond_tested", "{beyond}");
    assert_eq!(
        (&beyond["levels"], &beyond["paths"]),
        (&json!(null), &json!(null))
    );
    for sign in ["", "-"] {
        let last = format!("share?of=HDFCBANK&percent={sign}{furthest:.2}");
        let asked = held.read(&id, &last).await.body["asked"].clone();
        assert_eq!(asked["missing"], json!(null), "{asked}");
    }
    for (of, why) in [("RELIANCE", "no_prices"), ("banks", "not_tested")] {
        let asked = held.read(&id, &format!("share?of={of}&percent=0.1")).await;
        assert_eq!(asked.body["asked"]["missing"], json!(why));
    }
    for wrong in [
        "of=HDFCBANK&percent=0",
        "of=HDFCBANK&percent=20.01",
        "of=HDFCBANK&percent=0.105",
        "of=HDFCBANK&percent=NaN",
        "of=TCS&percent=1",
        "of=HDFCBANK",
        "percent=1",
    ] {
        let asked = held.read(&id, &format!("share?{wrong}")).await;
        assert_eq!(asked.status, 400, "{wrong}: {}", asked.text);
    }
    let old = held.read(&id, "share?version=7").await;
    assert_eq!(old.status, 409, "{}", old.text);
}

#[tokio::test]
async fn after_a_quarter_past_two_and_without_the_shares_nothing_is_asked() {
    let world = world();
    let (held, id) = started(&world, LATE).await;
    let told = held.read(&id, "share?of=HDFCBANK&percent=0.2").await;
    assert_eq!(told.body["asked"]["missing"], "too_late", "{}", told.text);
    assert_eq!(told.body["movers"][0]["refused"], "too_late");
    std::fs::remove_dir_all(world.folder().join("shares")).unwrap();
    let (held, id) = started(&world, LATE).await;
    let refused = held.read(&id, "share").await;
    let named = (422, "what_if_refused".to_string(), "no_shares".to_string());
    assert_eq!(refused_for(&refused), named);
    assert_eq!(offers_shares(&held).await, json!(false));
}
