use super::*;
use crate::whatif::own_part::AtAnEnd;
use std::collections::BTreeMap;
use time::Date;

fn day(days_left: usize, lively: f64, [real, lent]: [f64; 2]) -> OwnPartSeen {
    let among = Some(Among {
        real: 0.01 + real,
        at: [-0.2, -0.1, 0.01, 0.1, 0.2],
        apart: lent,
    });
    let end = AtAnEnd {
        went: 1.0,
        on_the_paths: [None; 3],
        pieces: Default::default(),
        small: [None; 3],
        on_the_side: Default::default(),
        lent: [among; 5],
        years: BTreeMap::new(),
    };
    OwnPartSeen {
        date: Date::MIN,
        days_left,
        lively,
        ends: [Some(end), None],
    }
}

fn days(of: impl Fn(f64) -> [f64; 2]) -> Vec<OwnPartSeen> {
    let day = |at: usize| {
        let share = (at as f64 + 0.5) / 300.0;
        let sign = [1.0, -1.0][at % 2];
        let noise = 0.6 + 0.8 * ((at * 37 % 300) as f64 / 300.0);
        let [real, lent] = of(share);
        let left = at % 2;
        day(
            left,
            share + left as f64,
            [sign * noise * real, noise * lent],
        )
    };
    (0..300).map(day).collect()
}

fn told(seen: &[OwnPartSeen]) -> Value {
    spells_json(seen)[TOLD_BY[0].0].clone()
}

#[test]
fn thirds_are_made_by_rank_within_each_number_of_days_left() {
    let told = told(&days(|_| [0.05, 0.05]));
    for third in THIRDS {
        assert_eq!(told["thirds"][third]["days"], json!(100), "{third}");
    }
    let sizes = THIRDS.map(|third| {
        let of = &told["thirds"][third]["expected_size_over_india_vix"];
        of.as_f64().unwrap()
    });
    assert!(sizes[0] < sizes[1] && sizes[1] < sizes[2]);
    assert!(sizes[0] >= 1.0, "half of the calm third has 1 day left");
}

#[test]
fn a_real_own_part_that_widens_with_the_day_while_the_lent_ones_do_not_is_worth_a_mark() {
    let widens = |share: f64| 0.05 * (0.5 + share);
    let worth = |of: &dyn Fn(f64) -> [f64; 2]| told(&days(of))["worth_a_mark"].clone();
    assert_eq!(worth(&|share| [widens(share), 0.05]), json!(true));
    assert_eq!(worth(&|share| [widens(share); 2]), json!(false));
    assert_eq!(worth(&|_| [0.05, 0.05]), json!(false));
    assert_eq!(worth(&|share| [0.05, widens(share)]), json!(false));
    assert_eq!(spells_json(&[])[TOLD_BY[1].0]["worth_a_mark"], json!(null));
}

#[test]
fn the_two_ratios_are_told_with_their_share_of_the_redraws() {
    let told = told(&days(|share| [0.05 * (0.5 + share), 0.05]));
    let of = |name: &str| {
        let larger = &told["larger_on_lively_days"][name];
        ["lively_over_calm", "above_one_in_so_many_redraws"].map(|of| larger[of].as_f64().unwrap())
    };
    let [real, lent] = DISTANCES.map(|(name, _)| of(name));
    assert!(real[0] > 1.6 && real[1] > 0.99, "{real:?}");
    assert!((lent[0] - 1.0).abs() < 0.1 && lent[1] < ENOUGH, "{lent:?}");
}
