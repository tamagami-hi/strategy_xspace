use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::play;

fn day(at: usize, dice: &mut SplitMix64, real_by: f64) -> BlindSeen {
    let real_at = dice.below(SHOWN as u64) as usize;
    let mut one = || dice.below(1_001) as f64 / 1_000.0 - 0.5;
    let traits = (0..SHOWN).map(|way| {
        let more = if way == real_at { real_by } else { 0.0 };
        std::array::from_fn(|of| one() + if of == 3 { more } else { 0.0 })
    });
    BlindSeen {
        date: Date::from_ordinal_date(2021, (at % 360 + 1) as u16).unwrap(),
        real_at,
        traits: traits.collect(),
        ways: vec![vec![10.0, 10.01, 10.02, 10.0, 9.99, 10.02]; SHOWN],
    }
}

fn days(real_by: f64) -> Vec<BlindSeen> {
    let mut dice = SplitMix64::new(12);
    (0..600).map(|at| day(at, &mut dice, real_by)).collect()
}

#[test]
fn days_like_their_paths_are_found_by_luck_alone_and_other_days_far_more_often() {
    let (right, of) = told_apart(&days(0.0)).unwrap();
    let [low, high] = alike(of, 1.0 / SHOWN as f64, 0.99);
    assert!(
        low <= right as f64 && right as f64 <= high,
        "{right} of {of}"
    );
    let (found, _) = told_apart(&days(0.6)).unwrap();
    assert!(found > 200, "{found}");
    assert_eq!(told_apart(&[]), None);
    assert_eq!(told_apart_json(&[])["the_real_one_found"], Value::Null);
}

#[test]
fn a_pack_shows_neither_date_nor_level_and_its_key_stands_apart() {
    let held = days(0.0);
    let [shown, key] = packs(&held).map(|mut held| held["packs"].take());
    let (shown, key) = (shown.as_array().unwrap(), key.as_array().unwrap());
    assert_eq!((shown.len(), key.len()), (PACKS, PACKS));
    assert_eq!(shown[0]["percent"][2], json!([0.0, 2.02]));
    let names: Vec<&String> = shown[0].as_object().unwrap().keys().collect();
    assert_eq!(names, ["every_minutes", "pack", "percent"]);
    let date = key[4]["date"].as_str().unwrap();
    let of = held
        .iter()
        .find(|day| day.date.to_string() == date)
        .unwrap();
    assert!(key[4]["real"].as_u64().unwrap() >= 1 && of.real_at < SHOWN);
}

#[test]
fn six_ways_are_shown_and_one_of_them_is_the_real_day() {
    let play = play(1);
    let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let seen = blind_seen(start).unwrap();
        let real = logs(&start.way.column(), 0);
        (seen, real)
    });
    let (seen, real) = found[0].found.clone().unwrap();
    assert_eq!((seen.ways.len(), seen.traits.len()), (SHOWN, SHOWN));
    let held = seen.ways.iter().filter(|way| **way == real).count();
    assert!(held == 1 && seen.ways[seen.real_at] == real);
    let size = seen.traits[seen.real_at][4];
    assert!(size > 0.1 && size < 1.0, "{size}");
}
