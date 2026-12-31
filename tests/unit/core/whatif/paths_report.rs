use super::*;
use crate::whatif::judging::{VARIANTS, WITH_A_LIKE_MORNING};
use crate::whatif::luck::Stands;
use crate::whatif::pin::PinSeen;
use crate::whatif::ranges::tests::days;
use crate::whatif::seen::AShare;
use crate::whatif::seen::tests::Made;
use crate::whatif::sharp_ends::{After, End};
use time::Date;

fn found(wild: impl Fn(usize) -> f64) -> Vec<Answered<Parts>> {
    let seen = days(
        300,
        |day, lively| (wild(day) * lively, wild(day) * lively),
        Made::liveliness,
    );
    let year = |day: usize| if day < 150 { 2021 } else { 2023 };
    let each = seen.into_iter().enumerate().map(|(at, mut seen)| {
        seen.date = Date::from_ordinal_date(year(at), (at % 150 + 1) as u16).unwrap();
        Answered {
            date: seen.date,
            form: VARIANTS[0],
            start: DECIDES,
            found: Ok(Parts {
                pin: Some(PinSeen {
                    date: seen.date,
                    strike: 25_000.0,
                    near: AShare {
                        real: at % 2 == 0,
                        paths: 0.5,
                    },
                }),
                seen: Some(seen),
                ..Parts::default()
            }),
        }
    });
    each.collect()
}

#[test]
fn the_years_it_was_not_chosen_on_are_judged_beside_all_days() {
    let wild = |day: usize| if day < 150 { 1.0 } else { 1.9 };
    let judged = judged(&found(wild), &[Part::Marks, Part::Pin]);
    let failed = |gate: &Gate| gate.failed.contains(&"B1 close".to_string());
    assert!(failed(&judged.later_years));
    let later = judged.json["years_it_was_not_chosen_on"]["marks"]
        .as_array()
        .unwrap();
    assert!(
        later
            .iter()
            .any(|mark| mark["mark"] == "B9" && mark["days"] == 150)
    );
    let starts = judged.json["starts"].as_object().unwrap();
    assert_eq!((starts.len(), &starts["09:45"]["days"]), (12, &json!(300)));
    assert!(
        !judged
            .gate
            .missing
            .iter()
            .any(|name| name.starts_with("B9"))
    );
    assert!(judged.prices_hold.is_none() && judged.json.get("small_moves").is_none());
}

#[test]
fn a_day_that_was_not_drawn_is_listed_by_its_reason_and_its_start() {
    let mut held = found(|_| 1.0);
    let date = held[0].date;
    held[0].found = Err("no_index".to_string());
    let judged = judged(&held, &[Part::Marks]);
    assert_eq!(
        judged.json["left_out"]["no_index"]["09:45"],
        json!([date.to_string()])
    );
    assert_eq!(judged.json["starts"]["09:45"]["days"], json!(299));
}

#[test]
fn a_third_passes_by_its_own_marks_and_never_without_a_day() {
    let right = judged(&found(|_| 1.0), &[Part::Marks]);
    assert!(right.thirds.iter().any(|passed| *passed));
    let none = judged(&[], &[Part::Marks]);
    assert!(!none.gate.passes && none.thirds == [false; 3]);
}

#[test]
fn the_marks_between_the_two_limits_are_counted_for_the_first_line() {
    let right = judged(&found(|_| 1.0), &[Part::Marks]);
    let named = right.json["gate"]["to_watch"].as_array().unwrap();
    assert_eq!(
        (right.to_watch, right.gate.watched.len()),
        (named.len(), named.len())
    );
    let said = |to_watch: usize| {
        Judged {
            to_watch,
            ..judged(&[], &[])
        }
        .said_to_watch()
    };
    let words = [
        "No mark holds by the wider limit alone.",
        "1 mark holds by the wider limit alone.",
        "3 marks hold by the wider limit alone.",
    ];
    assert_eq!([0, 1, 3].map(said), words);
}

#[test]
fn a_group_that_no_day_fell_into_is_named_on_the_first_line() {
    let all = judged(&found(|_| 1.0), &[Part::Marks]);
    assert_eq!(all.said_without_a_day(), "");
    let mut calm = found(|_| 1.0);
    for day in &mut calm {
        let seen = day.found.as_mut().unwrap().seen.as_mut().unwrap();
        seen.third = Some(0);
    }
    assert_eq!(
        judged(&calm, &[Part::Marks]).said_without_a_day(),
        " NO DAY AT ALL IN THE GROUPS: middle, nervous."
    );
}

#[test]
fn the_starts_before_the_first_are_told_apart_by_name_alone_and_judge_nothing() {
    let mut held = found(|_| 1.0);
    for (at, day) in held.iter_mut().enumerate() {
        day.start = BEFORE_THE_FIRST[at % 5];
    }
    let early = Part::from_name("early_starts").unwrap();
    assert!(!Part::ALL.contains(&early));
    let named = judged(&held, &[early]);
    let told = named.json["starts_before_the_first"].as_object().unwrap();
    let clocks: Vec<&String> = told.keys().collect();
    assert_eq!(clocks, ["09:20", "09:25", "09:30", "09:35", "09:40"]);
    assert!(
        told.values()
            .all(|start| start["days"] == 60 && start["marks"].is_array())
    );
    assert!(
        named.json.get("gate").is_none()
            && named.json["starts"]["09:45"]
                .as_object()
                .unwrap()
                .is_empty()
    );
    let unnamed = judged(&held, &[Part::Marks]);
    assert!(unnamed.json.get("starts_before_the_first").is_none());
    assert_eq!(unnamed.json["starts"]["09:45"]["days"], 0);
}

#[test]
fn the_ends_after_sharp_moves_are_told_by_name_alone_and_judge_nothing() {
    let mut held = found(|_| 1.0);
    let sharp = Part::from_name("sharp_moves").unwrap();
    assert!(!Part::ALL.contains(&sharp));
    for day in held.iter_mut() {
        if let Ok(parts) = &mut day.found {
            parts.sharp = Some(SharpSeen {
                date: day.date,
                after: After::FastAndYoung,
                ends: [Some(End::Inside); 2],
            });
        }
    }
    let told = |parts: &[Part]| judged(&held, parts).json;
    let named = told(&[sharp]);
    let fast = &named["after_sharp_moves"]["all_years"]["30_minutes"]["fast_and_young"];
    assert_eq!(
        (&fast["days"], &fast["outside"]),
        (&json!(300), &json!(0.0))
    );
    assert!(named.get("gate").is_none());
    assert!(told(&[Part::Marks]).get("after_sharp_moves").is_none());
}

#[test]
fn the_straddle_s_band_is_told_by_name_alone_and_judges_nothing() {
    let mut held = found(|_| 1.0);
    let band = Part::from_name("straddle_band").unwrap();
    assert!(!Part::ALL.contains(&band));
    for day in held.iter_mut() {
        if let Ok(parts) = &mut day.found {
            parts.band = Some(BandSeen {
                date: day.date,
                from: DECIDES,
                days_left: 0,
                found: Ok(Stands {
                    under: 0,
                    alike: 0,
                    of: 2_000,
                }),
            });
        }
    }
    let told = |parts: &[Part]| judged(&held, parts).json;
    let named = told(&[band]);
    let all = &named["the_straddles_band"]["all_days_as_one_season"];
    assert_eq!(
        (&all["days"], &all["the_line_stands_on"]),
        (&json!(300), &json!(280))
    );
    assert!(named.get("gate").is_none());
    assert!(told(&[Part::Marks]).get("the_straddles_band").is_none());
}

#[test]
fn the_days_with_too_few_that_began_alike_are_named_for_the_form_that_asks_for_them() {
    let mut held = found(|_| 1.0);
    let told = |held: &[Answered<Parts>]| {
        let judged = judged(held, &[Part::Marks]);
        judged.json["starts"]["09:45"]
            .get("days_with_too_few_that_began_alike")
            .cloned()
    };
    assert_eq!(told(&held), None);
    for day in &mut held {
        day.form = WITH_A_LIKE_MORNING;
    }
    assert_eq!(told(&held), Some(json!([])));
    let few = held[7].found.as_mut().unwrap().seen.as_mut().unwrap();
    few.few_began_alike = true;
    let date = few.date.to_string();
    assert_eq!(told(&held), Some(json!([date])));
}
