use super::reading::at_the;
use super::*;

const LATER: usize = 10;

async fn answers(world: &World) -> (Held, String, Vec<(String, Reply)>) {
    let held = Held::of(world).await;
    let id = held.opened(Some("candles"), LATE).await;
    let mut answers = vec![(
        "start".to_string(),
        held.put(&id, json!({"seed": 417})).await,
    )];
    let of = format!("spot,atm_straddle,atm_iv,futures_gap,pe:{OPENS_AT}");
    answers.push(("picture".to_string(), held.picture(&id, &of).await));
    let (now, later) = (at_the(0), at_the(LATER));
    for asked in [
        format!("chain?line=normal&ts={later}&spread=3"),
        format!("chain?line=real&ts={now}&spread=1"),
        format!("reading?line=lower&ts={later}&contract=pe:{OPENS_AT}"),
        format!("reading?line=normal&ts={later}&contract=atm_straddle"),
        format!("reading?line=real&ts={now}&contract=ce:{OPENS_AT}"),
    ] {
        let read = held.read(&id, &asked).await;
        answers.push((asked, read));
    }
    (held, id, answers)
}

#[tokio::test]
async fn the_whole_day_after_the_minute_altered_changes_no_answer() {
    let world = World::new();
    let (_, _, before) = answers(&world).await;
    let mut other = levels(DAY);
    for level in &mut other[LATE as usize + 1..] {
        *level += 40_000;
    }
    write_chain(&world.candles(), &other);
    let nifty = ("NIFTY", "NSE:NIFTY50-INDEX");
    write_index(&world.candles(), nifty, DAY, &other[..=WHOLE]);
    let (held, id, after) = answers(&world).await;
    for ((asked, one), (_, two)) in before.iter().zip(&after) {
        assert_eq!(one.status, 200, "{asked}: {}", one.text);
        assert!(one.text == two.text, "{asked} changed");
    }
    let picture = &before[1].1;
    for told in ["turns", "explained", "charts"] {
        assert_ne!(picture.body[told], Value::Null, "{told}");
    }
    held.go_to(&id, ends(LATE + 1)).await;
    held.drawn_at(&id, LATE + 1).await;
    let later = held.picture(&id, "spot").await;
    let lowest = later.body["charts"][0]["edges"]["lower"][0].as_i64();
    assert!(lowest.unwrap() > 0);
    assert!(later.body["charts"][0] != picture.body["charts"][0]);
}
