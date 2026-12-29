use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::{Play, play};
use crate::whatif::real_way::RealWay;

const FROM: usize = 30;
const ONE: usize = 40;

fn seen(play: &Play) -> OwnPartSeen {
    let found = asked((play, &play.today), REMEMBERS, &[FROM], |start| {
        let way = RealWay::of(start.known, start.day);
        own_part_seen(&Start {
            way: &way,
            ..*start
        })
        .unwrap()
    });
    found.into_iter().next().unwrap().found.unwrap()
}

fn dearer(heights: &mut [f64], times: f64) {
    heights[ONE..]
        .iter_mut()
        .for_each(|height| *height *= times);
}

#[test]
fn a_real_value_stands_among_weighed_ones_and_what_is_no_number_is_passed_over() {
    let values = [
        (3.0, 1.0),
        (1.0, 2.0),
        (2.0, 5.0),
        (f64::NAN, 9.0),
        (4.0, 0.0),
    ];
    let among = Among::of(values.into_iter(), 2.5).unwrap();
    assert_eq!(among.at, [1.0, 1.0, 2.0, 2.0, 3.0]);
    assert!(among.holds([0, 4]) && !among.holds([1, 3]));
    assert_eq!(Among::of(values.into_iter(), f64::NAN), None);
    assert_eq!(Among::of(std::iter::empty(), 1.0), None);
}

#[test]
fn what_past_days_and_the_real_day_did_of_themselves_is_told_apart_from_the_rule() {
    let mut beyond = 0;
    for days_left in [0, 1] {
        let calm = play(days_left);
        let mut moved = play(days_left);
        dearer(&mut moved.today.heights, 1.1);
        for day in &mut moved.world.days {
            dearer(&mut day.heights, 1.3);
        }
        let [calm, moved] = [calm, moved].map(|play| seen(&play));
        for (calm, moved) in calm.ends.iter().zip(&moved.ends) {
            let (calm, moved) = (calm.as_ref().unwrap(), moved.as_ref().unwrap());
            let own = calm.on_the_paths.iter().chain(&calm.lent);
            let own = own.zip(moved.on_the_paths.iter().chain(&moved.lent));
            for (at, (calm, moved)) in own.enumerate() {
                let Some((calm, moved)) = calm.as_ref().zip(moved.as_ref()) else {
                    let may_lie_beyond_the_strikes = PLACES.len() > at && PLACES[at].1 != 0.0;
                    assert!(may_lie_beyond_the_strikes && calm.is_none() && moved.is_none());
                    beyond += 1;
                    continue;
                };
                let real = moved.real - calm.real;
                assert!((real - 0.1).abs() < 0.02, "{real}");
                let middle = moved.at[MIDDLE] - calm.at[MIDDLE];
                assert!((0.2..0.34).contains(&middle), "{middle}");
            }
            let year = |end: &AtAnEnd| end.years[&2022];
            let mean = |of: OfAYear| of.ratio / of.weight;
            let ratio = mean(year(moved)) - mean(year(calm));
            assert!((ratio - 1.3_f64.ln()).abs() < 0.03, "{ratio}");
        }
    }
    assert!(beyond <= 2, "{beyond}");
}

#[test]
fn a_day_with_two_days_left_is_not_asked() {
    let play = play(2);
    let found = asked((&play, &play.today), REMEMBERS, &[FROM], |start| {
        own_part_seen(start)
    });
    assert_eq!(found[0].found, Ok(None));
}

fn day(date: Date, days_left: usize, real: f64) -> OwnPartSeen {
    let among = Some(Among {
        real,
        at: [-0.2, -0.1, 0.0, 0.1, 0.2],
    });
    let of = |weight: f64, ratio: f64| OfAYear {
        weight,
        ratio: weight * ratio,
        by_its_own_clock: 0.0,
    };
    let end = AtAnEnd {
        on_the_paths: [among; PLACES.len()],
        lent: [among, None, among],
        years: BTreeMap::from([(2021, of(3.0, 0.2)), (2022, of(1.0, 0.1))]),
    };
    OwnPartSeen {
        date,
        days_left,
        ends: [Some(end), None],
    }
}

#[test]
fn the_table_counts_by_days_left_by_the_judged_year_and_by_the_lenders_years() {
    let date = |year: i32| Date::from_ordinal_date(year, 40).unwrap();
    let seen = [
        day(date(2023), 0, 0.05),
        day(date(2023), 0, 0.15),
        day(date(2025), 1, -0.3),
    ];
    let told = own_part_json(&seen);
    assert_eq!(told["judges"], json!(false));
    let money = |group: &str, year: &str| {
        let hour = &told["groups"][group][year]["60_minutes"];
        let of = &hour["paths_at_the_money"];
        [
            "days",
            "real_above_the_middle",
            "real_within_the_half",
            "real_within_90",
        ]
        .map(|name| of[name].as_u64().unwrap())
    };
    assert_eq!(money(BOTH, "all_years"), [3, 2, 1, 2]);
    assert_eq!(money(LEFT[0], "2023"), [2, 2, 1, 2]);
    assert_eq!(money(LEFT[1], "2025"), [1, 0, 0, 0]);
    assert_eq!(told["groups"][LEFT[1]].get("2023"), None);
    let hour = &told["groups"][LEFT[0]]["all_years"]["60_minutes"];
    assert_eq!(hour[LENT[1]]["days"], json!(0));
    assert_eq!(hour[LENT[1]]["middle"], json!(null));
    let old = &hour["lenders_by_their_year"]["2021"];
    let near = |of: &Value, by_hand: f64| (of.as_f64().unwrap() - by_hand).abs() < 1e-12;
    assert!(near(&old["share_of_the_weight"], 0.75) && near(&old["ratio"], 0.2));
    assert!(near(&old["by_the_clock_of_its_own_day"], 0.0));
}
