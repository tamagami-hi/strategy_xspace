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

#[test]
fn a_year_is_a_run_of_neighbours_and_every_day_can_be_in_it() {
    let days: Vec<usize> = (0..10).collect();
    let (mut dice, mut met) = (SplitMix64::new(5), [false; 10]);
    for _ in 0..200 {
        let run = a_run(&days, Some(4), &mut dice);
        assert_eq!(run.len(), 4);
        assert!(run.windows(2).all(|two| two[1] == two[0] + 1), "{run:?}");
        run.iter().for_each(|day| met[*day] = true);
    }
    assert_eq!(met, [true; 10]);
    let next = dice.below(1_000);
    let mut again = SplitMix64::new(5);
    (0..200).for_each(|_| assert_eq!(a_run(&days, Some(4), &mut again).len(), 4));
    assert_eq!(a_run(&days, None, &mut again), &days[..]);
    assert_eq!(a_run(&days, Some(10), &mut again), &days[..]);
    assert_eq!(again.below(1_000), next);
}

#[test]
fn a_fixed_width_gives_way_to_luck_on_few_days_alone_and_never_grows_tighter() {
    let of = |mark: &'static str, days: usize, share: [f64; 2], found: f64| {
        let band = share.map(|share| share * days as f64);
        wider_where_luck_asks(Mark::of((mark, "close", BOTH), days, (found, band)))
    };
    let half = of("C2", 100, [0.45, 0.55], 38.0);
    assert_eq!((half.band, half.passes), ([34.0, 66.0], true));
    assert!(!of("C2", 100, [0.45, 0.55], 33.0).passes);
    let ninety = of("B1", 100, [0.85, 0.95], 79.0);
    assert!(ninety.passes && ninety.band[0] < 80.0, "{:?}", ninety.band);
    let many = of("B2", 4_000, [0.45, 0.55], 2_250.0);
    assert_eq!(many.band, [1_800.0, 2_200.0]);
    assert!(!many.passes);
    assert_eq!(of("B3", 100, [0.0, 0.01], 1.0).band, [0.0, 1.0]);
}

#[test]
fn a_ratio_is_told_against_its_own_limit_and_a_count_is_not() {
    let of = |mark: &'static str, found: f64, band: [f64; 2]| {
        against_its_limit(&Mark::of((mark, "close", BOTH), 100, (found, band)))
    };
    assert_eq!(of("B5", 3.0, [0.0, 4.0]), Some(0.75));
    assert_eq!(of("B8", 1.25, [0.9, 1.1]), Some(1.25));
    assert_eq!(of("hour_after", 1.5, [1.0, 1.4]), Some(1.25));
    assert_eq!(of("B5", 3.0, [0.0, 0.0]), None);
    assert_eq!(of("B1", 90.0, [85.0, 95.0]), None);
}

#[test]
fn a_year_is_judged_by_both_rules_on_the_same_trials() {
    let mut made = Made::new();
    let days: Vec<RightToolSeen> = (0..DAYS).map(|day| a_day(&mut made, day)).collect();
    let days: Vec<&RightToolSeen> = days.iter().collect();
    let told = told_by(&days, ASKED, 60);
    let year = &told["in_a_year"];
    assert_eq!(year["days"], 60);
    let of = |rule: &str, name: &str| {
        let right = &year[rule]["right_tools"]["each_day_by_itself"];
        assert_eq!(right["trials"], ASKED);
        right["lost"][name].as_u64().unwrap_or_default()
    };
    for name in ["B1 close", "B2 close", "B2 +60"] {
        let [stands, wider] =
            ["as_the_marks_stand", "wider_where_luck_asks"].map(|rule| of(rule, name));
        assert!(wider <= stands, "{name} {stands} {wider}");
    }
    assert!(of("as_the_marks_stand", "B2 close") > 0);
    assert_eq!(of("wider_where_luck_asks", "B2 close"), 0);
    let wrong = &year["wider_where_luck_asks"]["wrong_tools"][LAWS[1].name];
    assert_eq!(wrong["hold_every_list"], 0);
    let alone = told_by(&days, ASKED, DAYS + 1);
    assert_eq!(alone["right_tools"], told["right_tools"]);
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
    let told = told_by(&days, ASKED, A_YEAR);
    assert!(told["in_a_year"].is_null());
    assert_eq!(told["days"], DAYS);
    let of = |told: &Value, name: &str| told[name].as_u64().unwrap() as usize;
    let right = &told["right_tools"]["each_day_by_itself"];
    assert_eq!(of(right, "trials"), ASKED);
    let held = of(right, "hold_every_list");
    let lost = right["lost"].as_object().unwrap().values();
    let lost: usize = lost.map(|times| times.as_u64().unwrap() as usize).sum();
    assert!(held > 0 && ASKED - held <= lost, "{right}");
    assert_eq!(right["hold"].as_object().unwrap().len(), 2);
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
