use super::*;
use crate::whatif::behind::Form;
use crate::whatif::given::LEARNS_AT;
use crate::whatif::judging::tests::asked;
use crate::whatif::mover::tests::{beside, day_of, lively};
use crate::whatif::price::tests::Play;
use crate::whatif::shares::MoverMinute;
use crate::whatif::walk::tests::Bell;

const FORM: Form = Form {
    remembers: true,
    ..Form::plain(60)
};

#[test]
fn the_five_heaviest_of_the_morning_and_the_banks_are_asked_by_their_place() {
    let made = lively();
    let play = Play {
        world: made.world,
        today: made.today,
    };
    let table = play.world.table();
    let today = play.today.day.date;
    let mover = |name: &str, weight: f64, own: f64| {
        let mut rows = beside(&play.world, own, &mut Bell::new(7));
        rows.extend(day_of(today, &play.today.logs));
        let rows: Vec<MoverMinute> = rows
            .into_iter()
            .map(|row| MoverMinute {
                weight: Some(weight),
                ..row
            })
            .collect();
        Mover::of(name, &rows, &table)
    };
    let names = ["F", "B", "E", "A", "D", "C"];
    let weights = [0.01, 0.09, 0.03, 0.10, 0.04, 0.06];
    let each = names.iter().zip(weights);
    let mut movers: Vec<Mover> = each.map(|(name, by)| mover(name, by, 1.0)).collect();
    movers.push(mover(BANKS, 0.25, 0.6));
    let order: Vec<&str> = placed(&movers, today)
        .iter()
        .map(|(_, mover)| &mover.name[..])
        .collect();
    assert_eq!(order, ["A", "B", "C", "D", "E", BANKS]);
    let mut learnt = LearntOf::new();
    let found = asked((&play, &play.today), FORM, &[30, 330], |start| {
        given_seen(start, &movers, &mut learnt)
    });
    assert_eq!(learnt.len(), PLACES.len());
    let mut found = found.into_iter().map(|answer| answer.found.unwrap());
    let (first, late) = (found.next().unwrap(), found.next().unwrap());
    assert_eq!(
        first.iter().map(|seen| seen.place).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5]
    );
    for seen in &first {
        let hour = seen.found.unwrap();
        assert_eq!((seen.start, hour.knowing.of), (30, hour.without.of));
        assert!((100..200).contains(&hour.knowing.of));
        assert!(hour.misses.iter().all(|miss| miss.is_finite()) && hour.usual_hours != 0.0);
    }
    assert!(late.iter().all(|seen| seen.found == Err("no_prices")));
}

pub(crate) fn day_number(at: usize) -> Date {
    Date::from_julian_day(2_458_000 + at as i32).unwrap()
}

pub(crate) fn hour(at: usize, usual_hours: f64, tight: usize) -> Result<HourHeld, &'static str> {
    let stands = |under: usize| Stands {
        under,
        alike: 0,
        of: 200,
    };
    let place = at * 37 % 200;
    Ok(HourHeld {
        usual_hours,
        knowing: stands(place),
        without: stands(if place < 100 {
            place / tight
        } else {
            199 - (199 - place) / tight
        }),
        misses: [0.4, 0.5],
    })
}

#[test]
fn a_start_is_offered_only_where_both_ranges_hold_for_all_moves_and_for_the_large_ones() {
    let days =
        |start: usize, place: usize, found: &dyn Fn(usize) -> Result<HourHeld, &'static str>| {
            let each = (0..1_000).map(|at| GivenSeen {
                date: day_number(at),
                place,
                start,
                found: found(at),
            });
            each.collect::<Vec<GivenSeen>>()
        };
    let size = |at: usize| if at.is_multiple_of(5) { 2.5 } else { -0.5 };
    let held = |at: usize| hour(at, size(at), 4);
    let mut seen: Vec<GivenSeen> = (0..PLACES.len())
        .flat_map(|place| days(30, place, &held))
        .collect();
    seen.extend((0..HEAVIEST - 1).flat_map(|place| days(90, place, &held)));
    let crowded = |at: usize| match at.is_multiple_of(5) {
        true => hour(at, 2.5, 4).map(|hour| HourHeld {
            knowing: hour.without,
            ..hour
        }),
        false => held(at),
    };
    seen.extend(days(90, HEAVIEST - 1, &crowded));
    seen.extend(days(90, HEAVIEST, &held));
    seen.extend(days(150, 0, &|_| Err("no_weight")));
    let (told, holds) = given_told(&seen, &LEARNS_AT);
    assert_eq!(
        (&holds.tested[..], &holds.shares[..], &holds.banks[..]),
        (&LEARNS_AT[..], &[30][..], &[30, 90][..])
    );
    let more = HoldsAt {
        tested: vec![60],
        shares: vec![],
        banks: vec![60],
    };
    let both = holds.joined(more);
    assert_eq!(
        (both.tested.len(), both.shares, both.banks),
        (6, vec![30], vec![30, 60, 90])
    );
    assert_eq!(
        told["offered_at"],
        json!({"shares": [30], "banks": [30, 90]})
    );
    let first = &told["starts"]["30"]["the_heaviest"];
    let large = &first["moves_of_2_usual_hours_or_more"];
    assert_eq!(
        (&large["days"], &first["all_moves"]["days"]),
        (&json!(200), &json!(1_000))
    );
    assert_eq!(large["knowing"][0]["passes"], json!(true));
    assert_eq!(large["without_the_knowledge"][0]["passes"], json!(false));
    assert!((large["misses_less_by"].as_f64().unwrap() - 0.2).abs() < 1e-9);
    assert_eq!(first["fails_without_the_knowledge"], json!(true));
    let known_already = |at: usize| {
        held(at).map(|hour| HourHeld {
            without: hour.knowing,
            ..hour
        })
    };
    let (adds_nothing, _) = given_told(&days(30, HEAVIEST, &known_already), &LEARNS_AT);
    let banks = &adds_nothing["starts"]["30"]["the_banks"];
    assert_eq!(
        banks["moves_of_2_usual_hours_or_more"]["knowing"][0]["passes"],
        json!(true)
    );
    assert_eq!(adds_nothing["offered_at"]["banks"], json!([]));
    let right = &told["starts"]["30"]["a_right_tool_holds_it"];
    assert!(right["the_shares"]["if_each_stands_by_itself"].is_f64());
    assert!(told["starts"]["150"]["a_right_tool_holds_it"]["the_banks"].is_null());
    let refused = &told["starts"]["150"]["the_heaviest"];
    assert_eq!(refused["refused"], json!({"no_weight": 1_000}));
    assert_eq!(refused["holds"], json!(false));
    let nobody = (json!("no shares given"), HoldsAt::default());
    assert_eq!(given_told(&[], &LEARNS_AT), nobody);
}
