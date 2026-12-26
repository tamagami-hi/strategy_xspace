use super::*;
use crate::whatif::form::{Dial, Key, Shape, Way};
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::rules::Alone;
use time::macros::date;

struct ByWay {
    fall: f64,
    rise: f64,
}

impl Dialled for ByWay {
    fn shape(&self) -> Shape {
        Shape::Height
    }

    fn alone(&self, _: Key) -> Option<Alone> {
        Some(Alone::NOTHING)
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        let dial = match key.way {
            Way::Fall => self.fall,
            Way::Rise => self.rise,
        };
        Some(Dial::One { dial })
    }
}

const TRUE: ByWay = ByWay {
    fall: 1.4,
    rise: 0.8,
};
const NOTHING: ByWay = ByWay {
    fall: 0.0,
    rise: 0.0,
};

fn own_days(noise: f64, rule: &ByWay) -> Vec<OwnDay> {
    own_days_of(&TRUE, noise, rule)
}

fn own_days_of(market: &ByWay, noise: f64, rule: &ByWay) -> Vec<OwnDay> {
    let truth = Truth::Height {
        fall: market.fall,
        rise: market.rise,
    };
    let held = Held::of(Market {
        noise,
        ..Market::of(truth, weekdays(date!(2019 - 03 - 04), 8))
    });
    let days = held.market.days();
    days.iter()
        .filter(|day| day.days_left == 1)
        .map(|day| {
            let judged = Judged::read(*day, &held.market.frames(day), &held.known()).unwrap();
            own_day(&judged, 2019, rule)
        })
        .collect()
}

fn number(row: &Value, name: &str) -> f64 {
    row[name]
        .as_f64()
        .unwrap_or_else(|| panic!("{name} of {row}"))
}

fn of(days: &[OwnDay], after: &str) -> Value {
    of_side(days, after, "both")
}

fn of_side(days: &[OwnDay], after: &str, side: &str) -> Value {
    let rows = own_json(days);
    let rows = rows.as_array().unwrap().iter();
    let mut found =
        rows.filter(|row| (&row["after"], &row["group"]) == (&json!(after), &json!("1")));
    found.find(|row| row["side"] == side).unwrap().clone()
}

#[test]
fn the_noise_of_the_market_comes_back_with_its_own_size_and_no_link_to_the_index() {
    let days = own_days(0.02, &TRUE);
    let row = of(&days, "5");
    assert_eq!(row["days"], 4);
    let of_two_minutes = 0.02 / 3.0_f64.sqrt() * 2.0_f64.sqrt();
    let size = number(&row, "height_size");
    assert!((size / of_two_minutes - 1.0).abs() < 0.1, "{size}");
    let link = number(&row, "height_link");
    assert!(link.abs() < 0.15, "{link}");
}

#[test]
fn what_a_rule_leaves_out_is_found_in_the_own_part_linked_to_the_index() {
    let left_out = of(&own_days(0.002, &NOTHING), "60");
    assert!(number(&left_out, "height_link") < -0.8, "{left_out}");
    assert!(number(&left_out, "explained").abs() < 0.05, "{left_out}");
    let held = of(&own_days(0.002, &TRUE), "60");
    assert!(number(&held, "explained") > 0.8, "{held}");
    let sizes = number(&left_out, "height_size") / number(&held, "height_size");
    assert!(sizes > 2.0, "{sizes}");
}

#[test]
fn every_minute_has_its_step_over_the_five_before_it() {
    let days = own_days(0.002, &TRUE);
    let steps = days[0].steps.iter();
    let fives: Vec<&Step> = steps.filter(|step| step.after == After::Five).collect();
    assert!(fives.len() > 330, "{}", fives.len());
    let apart: Vec<u64> = fives
        .windows(2)
        .map(|pair| pair[1].second - pair[0].second)
        .collect();
    assert!(apart.iter().all(|apart| apart % 60 == 0 && *apart > 0));
    let text = own_csv(&days);
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("date,minute,days_left,rule_year,index_move,own_height,own_tilt")
    );
    assert_eq!(
        lines.clone().count(),
        days.iter()
            .flat_map(|day| &day.steps)
            .filter(|step| step.after == After::Five)
            .count()
    );
    let first: Vec<&str> = lines.next().unwrap().split(',').collect();
    assert_eq!(first[..4], ["2019-03-04", "09:25", "1", "2019"]);
    let height: f64 = first[5].parse().unwrap();
    assert!((height.ln() - fives[0].height).abs() < 1e-6);
}

#[test]
fn a_minute_without_a_smile_has_no_step_and_none_is_drawn_through_it() {
    let truth = Truth::Moves;
    let held = Held::of(Market::of(truth, weekdays(date!(2019 - 03 - 04), 2)));
    let day = held.market.days()[0];
    let mut frames = held.market.frames(&day);
    let gone = frames.remove(100).timestamp_ms / 1000 + 60;
    let judged = Judged::read(day, &frames, &held.known()).unwrap();
    let own = own_day(&judged, 2019, &NOTHING);
    let mut fives = own.steps.iter().filter(|step| step.after == After::Five);
    assert!(fives.clone().count() > 300);
    assert!(fives.all(|step| step.second != gone && step.second != gone + 300));
    let named = ["end_no_frame", "start_no_frame"].map(|name| (name.to_string(), 1));
    assert_eq!(own.missed, Missed::from(named));
}

#[test]
fn a_step_is_there_or_counted_by_its_cause_and_never_only_missing() {
    let truth = Truth::Moves;
    let held = Held::of(Market::of(truth, weekdays(date!(2019 - 03 - 04), 2)));
    let day = held.market.days()[0];
    let judged = Judged::read(day, &held.market.frames(&day), &held.known()).unwrap();
    let whole = own_day(&judged, 2019, &NOTHING);
    let minutes = judged.hours.close - judged.hours.open - FIRST_START;
    let every = (minutes - 300) / 60 + 1 + (minutes - 3600) / HOUR_STEPS_EVERY + 1;
    let counted = |day: &OwnDay| day.steps.len() as u64 + day.missed.values().sum::<u64>();
    assert_eq!(counted(&whole), every);
    struct Nothing;
    impl Dialled for Nothing {
        fn shape(&self) -> Shape {
            Shape::Height
        }
        fn alone(&self, _: Key) -> Option<Alone> {
            None
        }
        fn dial(&self, _: Key) -> Option<Dial> {
            None
        }
    }
    let without = own_day(&judged, 2019, &Nothing);
    assert!(without.steps.is_empty());
    assert_eq!(without.missed, Missed::from([(NO_DIAL.to_string(), every)]));
}

#[test]
fn a_day_older_than_every_rule_is_kept_but_counts_in_no_figure() {
    let days: Vec<OwnDay> = own_days(0.002, &TRUE)
        .into_iter()
        .map(|day| OwnDay {
            rule_year: 2020,
            ..day
        })
        .collect();
    assert_eq!(own_json(&days), json!([]));
    assert!(own_csv(&days).contains("\n2019-03-04,09:25,1,2020,"));
}

#[test]
fn a_rule_that_mirrors_falls_and_rises_shows_on_each_side_and_not_over_both() {
    let market = ByWay {
        fall: 1.4,
        rise: 0.4,
    };
    let mirrored = ByWay {
        fall: 0.9,
        rise: 0.9,
    };
    let days = own_days_of(&market, 0.002, &mirrored);
    let link = |side| number(&of_side(&days, "60", side), "height_link");
    assert!(link("both").abs() < 0.2, "{}", link("both"));
    assert!(link("fall") < -0.8, "{}", link("fall"));
    assert!(link("rise") > 0.8, "{}", link("rise"));
    let held = own_days_of(&market, 0.002, &market);
    for side in ["fall", "rise"] {
        let left = |days: &[OwnDay]| number(&of_side(days, "60", side), "height_mean");
        assert!(left(&days) > 10.0 * left(&held).abs(), "{side}");
    }
}

#[test]
fn the_steps_and_days_of_a_side_are_its_own_and_make_up_both() {
    let days = own_days(0.002, &TRUE);
    for after in ["5", "60"] {
        let count = |side, name| of_side(&days, after, side)[name].as_u64().unwrap();
        assert_eq!(count("fall", "days") + count("rise", "days"), 4);
        let steps = count("fall", "steps") + count("rise", "steps");
        assert_eq!(steps, count("both", "steps"));
        assert!(count("fall", "steps") > 0 && count("rise", "steps") > 0);
    }
}
