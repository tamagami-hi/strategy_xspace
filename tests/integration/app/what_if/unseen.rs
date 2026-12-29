use super::reading::at_the;
use super::*;
use crate::whatif_files::Made;
use crate::whatif_world::VIX;

const LATER: usize = 10;
const KEPT: u64 = 270;
const FELL: usize = 305;
const BEFORE_THE_FALL: u64 = 300;
const NOW: u64 = 330;
const SOURCES: [Option<&str>; 2] = [Some("candles"), None];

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

fn day_of(world: &World, after: i64) {
    let mut day = levels(DAY);
    for (minute, level) in day.iter_mut().enumerate() {
        let fell = 6_000 * (minute as i64 - FELL as i64).clamp(0, 8);
        let unseen = if minute as u64 > NOW { after } else { 0 };
        *level = OPENS_AT + (*level - OPENS_AT) / 4 - fell + unseen;
    }
    let wild = |minute: usize| VIX + if minute as u64 > NOW { 900 } else { 0 };
    let made = Made {
        levels: &day,
        vix: if after == 0 { |_| VIX } else { wild },
        ..Made::of(&day)
    };
    let candles = world.candles();
    made.write_chain(&candles);
    made.write_seconds(&world.archive());
    let whole: Vec<i64> = (0..=WHOLE).map(made.vix).collect();
    write_index(
        &candles,
        ("NIFTY", "NSE:NIFTY50-INDEX"),
        DAY,
        &day[..=WHOLE],
    );
    write_index(&candles, ("INDIAVIX", "NSE:INDIAVIX-INDEX"), DAY, &whole);
}

fn within(source: Option<&str>) -> u64 {
    if source.is_none() { 30 } else { 0 }
}

async fn an_hour_on(world: &World, source: Option<&str>) -> Vec<(String, Value)> {
    let held = Held::of(world).await;
    let id = held.opened(source, KEPT).await;
    let line = json!({"kind": "move", "percent": 0.5});
    let set = held.put(&id, json!({"seed": 417, "line": line})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    held.go_to(&id, ends(BEFORE_THE_FALL)).await;
    held.drawn_at(&id, BEFORE_THE_FALL).await;
    let calm = held.picture(&id, "spot").await.body;
    held.go_to(&id, ends(NOW)).await;
    held.drawn_at(&id, NOW).await;
    let state = held.go_to(&id, ends(NOW) + within(source)).await;
    let mut answers = vec![("state".to_string(), state)];
    let of = format!("spot,atm_straddle,atm_iv,futures_gap,pe:{OPENS_AT}");
    answers.push((of.clone(), held.picture(&id, &of).await.body));
    let (now, later) = (ends(NOW) * 1_000, ends(NOW + 12) * 1_000);
    let put = format!("contract=pe:{}", OPENS_AT - 40_000);
    for asked in [
        format!("chain?line=added&ts={later}&spread=3"),
        format!("chain?line=real&ts={now}&spread=1"),
        format!("reading?line=added&ts={later}&{put}"),
        format!("reading?line=normal&ts={later}&contract=atm_straddle"),
        format!("reading?line=real&ts={now}&{put}"),
    ] {
        let read = held.read(&id, &asked).await;
        assert_eq!(read.status, 200, "{asked}: {}", read.text);
        answers.push((asked, read.body));
    }
    answers.push(("before the fall".to_string(), calm));
    answers
}

#[tokio::test]
async fn an_hour_after_a_start_nothing_later_changes_an_answer_by_the_minute_or_by_the_second() {
    for source in SOURCES {
        let world = World::new();
        day_of(&world, 0);
        let before = an_hour_on(&world, source).await;
        let (state, picture) = (&before[0].1, &before[1].1);
        assert_eq!(state["near"].is_object(), source.is_none(), "{state}");
        assert_eq!(picture["ranked"]["closest"], json!([]), "{picture}");
        assert_eq!(picture["ranked"]["close_paths"], 0);
        let calm = &before.last().unwrap().1["ranked"];
        let close = calm["close_paths"].as_u64().unwrap() as usize;
        assert!(close > 0, "{calm}");
        assert_eq!(calm["closest"].as_array().unwrap().len(), close.min(10));
        assert_eq!(picture["ago"]["from_ts"], json!(ends(NOW) * 1_000));
        assert_eq!(picture["charts"][0]["lines"][3]["line"], "added");
        assert_eq!(before[4].1["peak"]["way"], "fall", "{}", before[4].1);
        day_of(&world, 40_000);
        let after = an_hour_on(&world, source).await;
        for ((asked, one), (_, two)) in before.iter().zip(&after) {
            assert!(one == two, "{source:?}: {asked} changed");
        }
    }
}
