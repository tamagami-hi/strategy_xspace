use super::*;
use crate::whatif::bends::tests::{grows_as, judged, market};
use crate::whatif::form::{Dial, Group, Key, Shape};
use crate::whatif::growth::{Growth, PLACES};
use crate::whatif::made::{Market, Truth};
use crate::whatif::rules::Alone;

struct Bends(Option<[Growth; 2]>);

impl Dialled for Bends {
    fn shape(&self) -> Shape {
        Shape::Blend
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        let left = usize::from(key.group == Group::OneLeft);
        Some(Alone {
            bend: self.0.map(|grows| grows[left]),
            ..Alone::NOTHING
        })
    }

    fn dial(&self, _: Key) -> Option<Dial> {
        Some(Dial::One { dial: 0.0 })
    }
}

const TODAY: Bends = Bends(None);

pub(crate) fn day(at: usize, near: [f64; 2], further: [f64; 2]) -> DayBeside {
    let first = Date::from_ordinal_date(2023, 2).unwrap();
    let place = |out| (out, at.is_multiple_of(2), After::Sixty);
    let missing = |rupees| Missing { options: 1, rupees };
    DayBeside {
        date: first + time::Duration::days(at as i64 / 2 * 7 + at as i64 % 2),
        days_left: at % 2,
        places: BTreeMap::from([
            (place(Out::Near), missing(near)),
            (place(Out::Further), missing(further)),
        ]),
        missed: Missed::new(),
    }
}

#[test]
fn single_predictions_may_not_get_worse_near_or_further_out_and_a_tenth_less_judges_nothing() {
    let same = [1.0, 1.0];
    let told = |days: &dyn Fn(usize) -> DayBeside| {
        let told = beside_json(&(0..80).map(days).collect::<Vec<DayBeside>>(), 200);
        (told["answer"].clone(), told["a_tenth_less"].clone())
    };
    let of = |answer: &str, less: bool| (json!(answer), json!(less));
    assert_eq!(told(&|at| day(at, same, [1.0, 0.89])), of("passed", true));
    assert_eq!(told(&|at| day(at, same, [1.0, 0.91])), of("passed", false));
    assert_eq!(told(&|at| day(at, same, [1.0, 1.019])), of("passed", false));
    assert_eq!(told(&|at| day(at, same, [1.0, 1.021])), of("failed", false));
    assert_eq!(
        told(&|at| day(at, [1.0, 1.004], [1.0, 0.8])),
        of("passed", true)
    );
    assert_eq!(
        told(&|at| day(at, [1.0, 1.006], [1.0, 0.8])),
        of("failed", true)
    );
    let now_and_then = |at: usize| {
        let with = if (at / 2).is_multiple_of(4) {
            1.6
        } else {
            0.82
        };
        day(at, same, [1.0, with])
    };
    assert_eq!(
        told(&now_and_then),
        of("failed", false),
        "0.015 worse in all, by luck"
    );
    assert_eq!(beside_json(&[], 200)["answer"], "not_read");
    let about = beside_json(&[], 200)["about"].to_string();
    assert!(about.contains("with_the_bend"));
}

#[test]
fn a_week_is_drawn_whole_and_every_row_adds_up_what_it_names() {
    let days: Vec<DayBeside> = (0..80)
        .map(|at| match at % 2 {
            0 => day(at, [2.0, 2.0], [1.0, 0.0]),
            _ => day(at, [2.0, 2.0], [1.0, 1.0]),
        })
        .collect();
    let told = beside_json(&days, 200);
    let row = |of: &str, strikes: &str| {
        let rows = told["rows"].as_array().unwrap().iter();
        let mut rows = rows.filter(|row| row["of"] == of && row["strikes"] == strikes);
        rows.next().unwrap().clone()
    };
    let further = row("all", "further_out");
    assert_eq!(
        (&further["options"], &further["less"]),
        (&json!(80), &json!(0.5))
    );
    assert_eq!(further["range"], json!([0.5, 0.5]), "each week holds both");
    assert_eq!(row("puts", "further_out")["less"], 1.0);
    assert_eq!(row("calls", "further_out")["less"], 0.0);
    assert_eq!(row("0_days_left", "further_out")["less"], 1.0);
    assert_eq!(row("1_day_left", "further_out")["less"], 0.0);
    assert_eq!(row("after_60", "near")["rupees_missed_with"], 160.0);
    assert_eq!(row("after_close", "near")["less"], Value::Null);
}

#[test]
fn in_a_market_that_bends_its_own_gain_misses_less_and_none_the_same() {
    let days = judged(Market {
        wings_still_from: 4.0,
        ..market(0.5, 0.0)
    });
    let read = |times: f64| -> Vec<DayBeside> {
        let bent = Bends(Some(grows_as(&days, times)));
        let day = days.iter().map(|day| beside(day, 900, [&TODAY, &bent]));
        day.collect()
    };
    let less = |days: &[DayBeside], out: Out| {
        let mut all = Missing::default();
        let places = days.iter().flat_map(|day| &day.places);
        for (_, missing) in places.filter(|(place, _)| place.0 == out) {
            all.add(1.0, missing);
        }
        all.less().unwrap()
    };
    let right = read(1.0);
    let (near, further) = (less(&right, Out::Near), less(&right, Out::Further));
    assert!(further > 0.4 && near > 0.0, "{further} {near}");
    let nothing = read(0.0);
    assert!(less(&nothing, Out::Further).abs() < 1e-9);
    let mut judged_after = right.iter().flat_map(|day| day.places.keys());
    assert!(judged_after.all(|place| JUDGED_AFTER.contains(&place.2)));
    let on_an_expiry = right.iter().filter(|day| day.days_left == 0);
    let mut on_an_expiry = on_an_expiry.flat_map(|day| day.places.keys());
    assert!(
        !on_an_expiry.any(|place| place.2 == After::Close),
        "settled"
    );
}

#[test]
fn where_the_middle_grows_and_the_wings_stand_still_the_usual_smile_follows_both() {
    let days = judged(Market {
        wings_still_from: 2.0,
        truth: Truth::Moves,
        ..market(0.5, 0.0)
    });
    let grows = grows_as(&days, 1.0);
    let gain = grows[0].gain;
    let mean = |a: usize, b: usize| (gain[a] + gain[b]) / 2.0;
    let (one, two, four) = (mean(4, 7), mean(2, 9), mean(0, 11));
    assert!(one > 0.0 && two > one, "{gain:?}");
    assert!(four < two, "x squared would say 4 times: {gain:?}");
    let bent = Bends(Some(grows));
    let read: Vec<DayBeside> = days
        .iter()
        .map(|day| beside(day, 900, [&TODAY, &bent]))
        .collect();
    let told = beside_json(&read, 200);
    assert_eq!(told["answer"], "passed", "{told}");
    let rows = told["rows"].as_array().unwrap().iter();
    let mut further = rows.filter(|row| row["of"] == "all" && row["strikes"] == "further_out");
    let less = further.next().unwrap()["less"].as_f64().unwrap();
    assert!(less > 0.4, "{less}");
}

#[test]
fn an_option_that_only_one_of_the_two_can_price_is_out_for_both_and_counted() {
    let days = judged(market(0.5, 0.0));
    let no_smile = Growth {
        level: [0.0; PLACES.len()],
        gain: [f64::INFINITY; PLACES.len()],
    };
    let read = beside(&days[1], 900, [&TODAY, &Bends(Some([no_smile; 2]))]);
    let whole = beside(&days[1], 900, [&TODAY, &TODAY]);
    let options = |day: &DayBeside| -> u64 {
        day.places
            .values()
            .map(|held| u64::from(held.options))
            .sum()
    };
    let alone = read.missed["contract_priced_only_without_the_bend"];
    assert!(alone > 0);
    assert_eq!(options(&read) + alone, options(&whole));
}
