use super::*;
use crate::whatif::luck::Stands;
use time::Duration;
use time::macros::date;

const FIRST: Date = date!(2021 - 12 - 01);

fn seen(at: usize, found: Result<bool, &'static str>) -> BandSeen {
    BandSeen {
        date: FIRST + Duration::days(at as i64),
        from: 30,
        days_left: at % 2,
        found: found.map(|inside| Stands {
            under: if inside { 1_000 } else { 0 },
            alike: 0,
            of: 2_000,
        }),
    }
}

#[test]
fn the_line_of_a_day_is_told_by_the_days_before_it_and_a_year_begins_anew() {
    let is_inside = |at: usize| !(10..17).contains(&at) && at != 20;
    let mut days: Vec<BandSeen> = (0..45).map(|at| seen(at, Ok(is_inside(at)))).collect();
    days.push(seen(45, Err("no_price_an_hour_later")));
    days.reverse();
    let told = band_json(&days);
    let all = &told["all_days_as_one_season"];
    assert_eq!((&all["days"], &all["inside"]), (&json!(45), &json!(37)));
    assert_eq!(all["days_after_the_first_20"], 25);
    let each = told["days"].as_array().unwrap();
    let stands = each.iter().enumerate();
    let stands = stands.filter(|(_, day)| day["the_line_stands"] == json!(true));
    let stands: Vec<usize> = stands.map(|(at, _)| at).collect();
    assert_eq!(stands, (20..=31).collect::<Vec<usize>>());
    assert_eq!(all["the_line_stands_on"], stands.len());
    let at_20 = json!({
        "day": "2021-12-21",
        "days_left": 0,
        "inside": false,
        "before": {"counted": 20, "inside": 13},
        "the_line_stands": true,
    });
    assert_eq!(each[20], at_20);
    assert_eq!(each[32]["before"], json!({"counted": 20, "inside": 14}));
    let years = &told["each_year_as_its_own_season"];
    assert_eq!(years["2021"]["days"], 31);
    assert_eq!(years["2021"]["the_line_stands_on"], 11);
    let next = json!({
        "days": 14,
        "inside": 14,
        "days_after_the_first_20": 0,
        "the_line_stands_on": 0,
    });
    assert_eq!(years["2022"], next);
    let nowhere = json!({"no_price_an_hour_later": ["2022-01-15"]});
    assert_eq!(told["counted_nowhere"], nowhere);
    assert_eq!(
        (&told["judges"], &told["asked_from"]),
        (&json!(false), &json!(["09:45"]))
    );
}
