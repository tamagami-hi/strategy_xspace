use super::*;
use crate::whatif::ceiling::tests::made_days;
use crate::whatif::errors::Hour;
use crate::whatif::walk::tests::Bell;

fn told(lean: impl Fn(usize, usize) -> f64) -> Value {
    let mut bell = Bell::new(11);
    let mut days = Vec::new();
    for days_left in 0..=5 {
        days.extend(made_days((300, days_left), |(_, rule), _, _| {
            lean(days_left, rule) + 0.03 * bell.drawn()
        }));
    }
    let nothing = made_days((60, 2), |_, _, _| 0.0);
    let [plain, known] = [ceiling_json(&nothing, &days), ceiling_json(&days, &nothing)];
    assert_eq!(plain["groups"]["2"]["days"], 60);
    let held = |group: &str| known["groups"][group]["days"].as_u64().unwrap();
    assert_eq!(["3", "4_or_more", TOGETHER].map(held), [300, 600, 1_200]);
    assert_eq!(
        known["a_search_is_built"], false,
        "the rule's forward decides nothing"
    );
    plain
}

fn because(told: &Value) -> Vec<String> {
    let each = told["because_of"].as_array().unwrap().iter();
    each.map(|row| format!("{} {}", row["days_left"], row["by"]).replace('"', ""))
        .collect()
}

#[test]
fn a_lean_that_is_left_in_one_group_asks_for_a_search_and_names_it() {
    let every = told(|left, _| if left > 1 { 0.02 } else { 0.0 });
    let found = because(&every);
    for group in ["2", "3", "4_or_more", TOGETHER] {
        assert!(found.contains(&format!("{group} shifts")), "{found:?}");
    }
    let told = told(|left, _| if left == 3 { 0.02 } else { 0.0 });
    assert_eq!(told["a_search_is_built"], true);
    let found = because(&told);
    assert!(found.contains(&"3 shifts".to_string()), "{found:?}");
    assert!(
        !found
            .iter()
            .any(|because| because.starts_with(['2', '4']) && !because.contains("or_more"))
    );
    let named: Vec<&String> = told["groups"].as_object().unwrap().keys().collect();
    let mut names = ["0", "1", "2", "3", "4_or_more", TOGETHER];
    names.sort_unstable();
    assert_eq!(named, names);
    let last = &told["groups"]["1"][KNOWING];
    assert!(last["numbers"].is_null() && last["shifts"]["close"]["on_themselves"].is_f64());
    let shift = &told["groups"]["3"][KNOWING]["each_shift_on_themselves"][0];
    assert_eq!(
        shift["cell"],
        "puts below_half_a_percent after a fall at 60"
    );
}

#[test]
fn numbers_that_miss_less_ask_for_one_and_luck_or_the_last_two_days_never() {
    let better = told(|left, rule| match (left, rule) {
        (0 | 1, 0) => 0.05,
        (_, 0) => 0.02,
        (2, 1) => 0.0,
        _ => 0.02,
    });
    assert!(because(&better).contains(&"2 numbers".to_string()));
    assert!(!because(&better).contains(&"3 numbers".to_string()));
    let luck = told(|left, _| if left < 2 { 0.05 } else { 0.0 });
    assert_eq!(
        (&luck["a_search_is_built"], &luck["because_of"]),
        (&json!(false), &json!([]))
    );
    assert_eq!(luck["asked_for"], 0.01);
}

#[test]
fn a_gain_that_hangs_on_one_week_asks_for_no_search() {
    let of = |in_one_week: bool| {
        let mut bell = Bell::new(13);
        made_days((300, 2), move |(at, rule), _, _| {
            let heavy = in_one_week && at % 3 == 0 && at < 21;
            let better = match (heavy, in_one_week) {
                (true, _) => 0.3,
                (false, true) => 0.021,
                (false, false) => 0.015,
            };
            let shared = if heavy { 0.5 } else { 0.02 };
            let off = if rule == 0 { shared } else { better };
            off * (1.0 + 0.01 * bell.drawn())
        })
    };
    let numbers = |days: &[CeilingDay]| {
        let told = ceiling_json(days, days);
        let gain = &told["groups"]["2"][KNOWING]["numbers"]["the_three_added"];
        assert!(
            gain["by_the_other_years"].as_f64().unwrap() > 0.05,
            "{gain}"
        );
        because(&told).contains(&"2 numbers".to_string())
    };
    assert_eq!(
        [true, false].map(|heavy| numbers(&of(heavy))),
        [false, true]
    );
}

#[test]
fn a_shift_of_a_cell_and_one_by_the_hour_are_told_apart() {
    let mut bell = Bell::new(17);
    let days = made_days((300, 2), |_, cell, _| {
        let lean = f64::from(u8::from(cell.hour == Some(Hour::Morning)));
        0.05 * lean + 0.01 * bell.drawn()
    });
    let told = &ceiling_json(&days, &days)["groups"]["2"][KNOWING];
    let gain = |part: &str| {
        let gain = &told[part]["the_three_added"]["by_the_other_years"];
        gain.as_f64().unwrap()
    };
    assert!(gain("shifts_by_the_hour") > gain("shifts") + 0.2, "{told}");
}
