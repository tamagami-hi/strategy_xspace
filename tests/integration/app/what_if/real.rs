use super::*;

const NAMES: [&str; 2] = ["atm_straddle", "atm_iv"];

fn alike(one: &Value, other: &Value) -> f64 {
    let (one, other) = (one.as_array().unwrap(), other.as_array().unwrap());
    assert_eq!(one.len(), other.len());
    let same = one.iter().zip(other).filter(|(one, other)| one == other);
    same.count() as f64 / one.len() as f64
}

#[tokio::test]
async fn the_real_day_at_the_money_is_answered_by_the_minute_and_by_the_second() {
    let world = World::new();
    let held = Held::of(&world).await;
    for source in [Some("candles"), None] {
        let id = held.opened(source, LATE).await;
        let [straddle, volatility] = NAMES.map(|name| format!("real?of={name}"));
        let straddle = held.read(&id, &straddle).await;
        let volatility = held.read(&id, &volatility).await;
        for read in [&straddle, &volatility] {
            assert_eq!(read.status, 200, "{source:?} {}", read.text);
        }
        let series = |name| format!("{REPLAYS}/{id}/series?of={name}");
        let path = series(NAMES[0]);
        let near = held.app.call(Method::GET, &path, &held.ann, None).await;
        for name in ["from_ts", "after"] {
            assert_eq!(straddle.body[name], near.body[name], "{source:?} {name}");
        }
        let value = alike(&straddle.body["value"], &near.body["value"]);
        assert!(value > 0.9, "{source:?} {value}");
        let strikes = alike(&straddle.body["strike"], &volatility.body["strike"]);
        assert_eq!(strikes, 1.0, "{source:?}");
        let read = volatility.body["value"].as_array().unwrap().iter();
        let known = read.filter(|value| value.is_i64()).count();
        assert!(known > LATE as usize / 2, "{source:?} {known}");
        for of in ["real", "real?of=spot", "real?of=straddle&strike=2500000"] {
            assert_eq!(held.read(&id, of).await.status, 400, "{source:?} {of}");
        }
        let path = format!("{REPLAYS}/{id}/what-if/real?of=atm_straddle");
        let other = held.app.call(Method::GET, &path, &held.bob, None).await;
        assert_eq!(other.status, 404);
    }
}
