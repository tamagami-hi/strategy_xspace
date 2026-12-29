use super::*;
use crate::whatif::seen::tests::Made;
use time::macros::date;

const DAYS: usize = 120;
const TRUTHS: usize = 8;
const ASKED: usize = 12;

fn stands(place: usize) -> Stands {
    Stands {
        under: place,
        alike: 1,
        of: 1_000,
    }
}

#[test]
fn real_days_are_told_by_their_own_order_alone_however_far_off_the_paths_are() {
    let sizes = [990, 10, 995, 500].map(stands);
    assert_eq!(even_places(&sizes), [0.625, 0.125, 0.875, 0.375]);
    assert!(even_places(&[]).is_empty());
}

#[test]
fn blocks_keep_days_together_that_stand_a_week_apart() {
    let lively = |day: usize| 0.25 + 0.5 * ((day / 40) % 2) as f64;
    let even: Vec<f64> = (0..400).map(lively).collect();
    let mut dice = SplitMix64::new(3);
    let (mut alike, mut asked, mut share) = (0, 0, 0.0);
    for _ in 0..200 {
        let drawn = in_blocks(&even, &mut dice);
        assert_eq!(drawn.len(), 400);
        alike += drawn.windows(6).filter(|six| six[0] == six[5]).count();
        asked += drawn.len() - 5;
        share += drawn.iter().sum::<f64>() / 400.0 / 200.0;
    }
    let alike = alike as f64 / asked as f64;
    assert!((0.76..0.84).contains(&alike), "{alike}");
    assert!((share - 0.5).abs() < 0.03, "{share}");
}

fn a_day(made: &mut Made, day: usize) -> RightToolSeen {
    let paths = made.paths(Made::liveliness);
    let mut seen = |times: f64| {
        let lively = times * made.liveliness();
        let way = made.way(lively, lively);
        Seen {
            third: Some(day % 3),
            days_left: day % 5,
            ..made.seen(&paths, way)
        }
    };
    let truths = (0..TRUTHS).map(|_| Truth {
        seen: seen(1.0),
        priced: None,
        cooled: None,
    });
    let by_its_own = truths.collect();
    let by_a_law = [1.0, 2.2].map(|times| (0..TRUTHS).map(|_| seen(times)).collect());
    RightToolSeen {
        date: date!(2022 - 01 - 01) + time::Duration::days(day as i64),
        real_size: stands(500),
        by_its_own,
        by_a_law,
    }
}

#[test]
fn right_tools_hold_and_one_that_is_far_too_narrow_never_does() {
    let mut made = Made::new();
    let days: Vec<RightToolSeen> = (0..DAYS).map(|day| a_day(&mut made, day)).collect();
    let days: Vec<&RightToolSeen> = days.iter().rev().collect();
    let told = told_by(&days, ASKED);
    assert_eq!(told["days"], DAYS);
    let of = |told: &Value, name: &str| told[name].as_u64().unwrap() as usize;
    let right = &told["right_tools"]["each_day_by_itself"];
    assert_eq!(of(right, "trials"), ASKED);
    let held = of(right, "hold_every_list");
    let lost = right["lost"].as_object().unwrap().values();
    let lost: usize = lost.map(|times| times.as_u64().unwrap() as usize).sum();
    assert!(held > 0 && ASKED - held <= lost, "{right}");
    assert_eq!(right["hold"].as_object().unwrap().len(), 1);
    assert_eq!(right["hold_the_index_s_and_the_prices"], held);
    let [first, second] = LAWS.map(|law| &told["wrong_tools"][law.name]);
    assert!(of(first, "hold_every_list") > 0, "{first}");
    assert_eq!(of(second, "hold_every_list"), 0);
    assert_eq!(second["lost"]["B1 close"], ASKED);
    let not_asked = second["not_asked"].as_object().unwrap();
    assert!(not_asked.keys().all(|name| name.starts_with("B8")));
    assert_eq!(
        right_tool_json(&[])["right_tools"]["each_day_by_itself"]["trials"],
        0
    );
}
