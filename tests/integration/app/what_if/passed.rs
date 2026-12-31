use super::reading::started;
use super::*;

const FIRST: u64 = 5;

fn cells(chain: &Value, name: &str) -> Vec<Value> {
    let rows = chain["strikes"].as_array().unwrap().iter();
    rows.map(|row| row["ce"][name].clone()).collect()
}

#[tokio::test]
async fn the_real_chain_is_read_at_every_minute_that_has_passed_and_a_drawn_line_is_not() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let ts = |minute: u64| ends(minute) * 1_000;
    let now = held.drawn_at(&id, LATE).await["minute_ts"].clone();
    assert_eq!(now, json!(ts(LATE)));
    let at = |line: &str, ts: u64| format!("chain?line={line}&ts={ts}");
    let newest = held.read(&id, &at("real", ts(LATE))).await.body;
    for minute in [FIRST, 100, LATE - 1] {
        let read = held.read(&id, &at("real", ts(minute))).await;
        assert_eq!(read.status, 200, "{minute}: {}", read.text);
        let chain = read.body;
        let level = levels(DAY)[minute as usize];
        assert_eq!(
            (&chain["ts"], &chain["spot_paise"], &chain["missing"]),
            (&json!(ts(minute)), &json!((level + 2) / 5 * 5), &json!({}))
        );
        let of = format!("series?of=ce&strike_paise={OPENS_AT}");
        let path = format!("{REPLAYS}/{id}/{of}");
        let day = held.app.call(Method::GET, &path, &held.ann, None).await;
        let rows = chain["strikes"].as_array().unwrap();
        let mut rows = rows.iter().filter(|row| row["strike_paise"] == OPENS_AT);
        assert_eq!(
            rows.next().unwrap()["ce"]["price_paise"],
            day.body["value"][minute as usize - 1]
        );
        assert_eq!(
            cells(&chain, "at_the_start_paise"),
            cells(&newest, "price_paise")
        );
    }
    let refused = [
        at("real", ts(FIRST - 1)),
        at("real", ts(100) + 1_000),
        at("real", ts(100) + 1),
        at("normal", ts(LATE - 1)),
        format!(
            "reading?line=real&ts={}&contract=ce:{OPENS_AT}",
            ts(LATE - 1)
        ),
    ];
    for path in refused {
        let read = held.read(&id, &path).await;
        assert_eq!(read.status, 400, "{path}: {}", read.text);
    }
}
