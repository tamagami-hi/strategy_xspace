use super::*;
use crate::whatif::along::tests::OneRule;
use crate::whatif::behind::Form;
use crate::whatif::behind::named_tests::a_clock_that_changes;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::form::Shape;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::{Play, play};
use crate::whatif::real_way::RealWay;
use time::macros::date;

const FROM: usize = 30;
const ONE: usize = 40;

fn seen(play: &Play) -> OwnPartSeen {
    seen_by((play, REMEMBERS), |_| Some(RULE))
}

fn seen_by<R: Dialled>(
    (play, form): (&Play, Form),
    rule_of: impl Fn(Date) -> Option<R>,
) -> OwnPartSeen {
    let found = asked((play, &play.today), form, &[FROM], |start| {
        let way = RealWay::of(start.known, start.day);
        let start = Start {
            way: &way,
            ..*start
        };
        own_part_seen(&start, &rule_of).unwrap()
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
    assert_eq!(among.apart, 0.0);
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
            let each = |end: &AtAnEnd| {
                let paths = [&end.on_the_paths[..], &end.pieces.map(|pieces| pieces[0])].concat();
                [paths, end.lent.to_vec()].concat()
            };
            let own = each(calm).into_iter().zip(each(moved));
            for (at, (calm, moved)) in own.enumerate() {
                let Some((calm, moved)) = calm.as_ref().zip(moved.as_ref()) else {
                    let may_lie_beyond_the_strikes = [0, 2, 3, 4].contains(&at);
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
    assert!(beyond <= 4, "{beyond}");
}

const A_CLOCK_CHANGES: Date = date!(2022 - 05 - 16);
const OTHER: OneRule = OneRule {
    shape: Shape::Slope,
    bent: false,
};

fn at_the_first_end(play: &Play, form: Form, since: Date) -> AtAnEnd {
    let ruled = |date: Date| (date >= since).then_some(OTHER);
    let [end, _] = seen_by((play, form), ruled).ends;
    end.unwrap()
}

#[test]
fn a_lender_is_told_by_old_and_new_clock_crossed_with_old_and_new_rule() {
    let mut play = play(0);
    play.world.past = a_clock_that_changes(A_CLOCK_CHANGES);
    let own_clock = Form {
        own_clock: true,
        ..REMEMBERS
    };
    let end = at_the_first_end(&play, REMEMBERS, date!(2022 - 01 - 01));
    let [today, _, clock, rule, both] = end.lent.map(|lent| lent.unwrap().at);
    let four = [today, clock, rule, both];
    for (at, one) in four.iter().enumerate() {
        assert!(four[at + 1..].iter().all(|other| one != other), "{at}");
    }
    let by_the_form = at_the_first_end(&play, own_clock, date!(2022 - 01 - 01));
    let of_the_form = by_the_form.lent.map(|lent| lent.unwrap().at);
    let [today, _, own, rule_there, both_there] = of_the_form;
    assert_eq!(
        [today, own, rule_there, both_there],
        [clock, clock, both, both]
    );
    let year = end.years[&2022];
    assert_eq!(year.ruled, year.weight);
    assert_ne!(year.by_both, year.by_its_own_rule);
    assert_ne!(year.by_its_own_rule, year.ratio);
}

#[test]
fn a_lender_from_before_the_first_rule_is_left_out_where_its_own_rule_is_asked() {
    let play = play(0);
    let all = at_the_first_end(&play, REMEMBERS, date!(2022 - 01 - 01));
    let some = at_the_first_end(&play, REMEMBERS, date!(2022 - 04 - 01));
    let none = at_the_first_end(&play, REMEMBERS, date!(2023 - 01 - 01));
    assert_eq!(all.lent[..3], some.lent[..3]);
    assert_ne!(all.lent[3..], some.lent[3..]);
    assert_eq!(none.lent[3..], [None, None]);
    let share = |end: &AtAnEnd| share_with_a_rule(&end.years);
    assert_eq!([share(&all), share(&none)], [1.0, 0.0]);
    assert!((0.1..0.9).contains(&share(&some)), "{}", share(&some));
}

#[test]
fn the_height_alone_leaves_out_what_the_smile_s_tilt_added_far_out() {
    let calm = play(1);
    let mut leaning = play(1);
    for (at, day) in leaning.world.days.iter_mut().enumerate() {
        day.leans = [-0.2, 0.2][at / 4 % 2];
    }
    let [calm, leaning] = [calm, leaning].map(|play| {
        let [end, _] = seen(&play).ends;
        end.unwrap()
    });
    let wide = |among: Option<Among>| among.map(|among| among.at[4] - among.at[0]);
    let mut asked = 0;
    for (alone, place) in [(0, 0), (1, 2)] {
        let of = |end: &AtAnEnd| {
            let far = wide(end.on_the_paths[place])?;
            Some([far, wide(end.pieces[alone][0])?])
        };
        let Some((calm, leaning)) = of(&calm).zip(of(&leaning)) else {
            continue;
        };
        let [far, by_height] = [0, 1].map(|of| (leaning[of] - calm[of]).abs());
        assert!(far > 5.0 * by_height, "{place}: {far} and {by_height}");
        asked += 1;
    }
    assert!(asked > 0);
}

#[test]
fn a_day_with_two_days_left_is_not_asked() {
    let play = play(2);
    let found = asked((&play, &play.today), REMEMBERS, &[FROM], |start| {
        own_part_seen(start, |_| Some(RULE))
    });
    assert_eq!(found[0].found, Ok(None));
}

fn day(date: Date, days_left: usize, (real, went): (f64, f64)) -> OwnPartSeen {
    let among = Some(Among {
        real,
        at: [-0.2, -0.1, 0.0, 0.1, 0.2],
        apart: 0.1,
    });
    let of = |weight: f64, ratio: f64| OfAYear {
        weight,
        ratio: weight * ratio,
        by_its_own_clock: 0.0,
        ruled: 0.0,
        by_its_own_rule: 0.0,
        by_both: 0.0,
        small: Small::default(),
    };
    let end = AtAnEnd {
        went,
        on_the_paths: [among; PLACES.len()],
        pieces: [[None; 4], [among; 4]],
        small: [None; SMALL],
        on_the_side: Default::default(),
        lent: [among, None, among, None, None],
        years: BTreeMap::from([(2021, of(3.0, 0.2)), (2022, of(1.0, 0.1))]),
    };
    OwnPartSeen {
        date,
        days_left,
        lively: 1.0,
        ends: [Some(end), None],
    }
}

#[test]
fn the_table_counts_by_days_left_by_the_judged_year_and_by_the_lenders_years() {
    let date = |year: i32| Date::from_ordinal_date(year, 40).unwrap();
    let seen = [
        day(date(2023), 0, (0.05, -20.0)),
        day(date(2023), 0, (0.15, 30.0)),
        day(date(2025), 1, (-0.3, -1.0)),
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
    assert_eq!(money(BOTH, WENT[0]), [2, 1, 1, 1]);
    assert_eq!(money(BOTH, WENT[1]), [1, 1, 0, 1]);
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
    assert_eq!(old["by_the_rule_of_its_own_year"], json!(null));
    assert_eq!(hour["share_with_a_rule_of_its_own_year"], json!(0.0));
}
