use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::play;
use time::Duration;
use time::macros::date;

const TEN: u16 = 10 * 60;
const TWO: u16 = 14 * 60;

fn event(date: Date, words: &str) -> Entered {
    Entered::of(date, "policy", words).unwrap()
}

#[test]
fn a_day_with_two_hours_has_none_and_one_without_an_hour_is_an_event_all_the_same() {
    let [one, two, three] = [1, 2, 3].map(|day| date!(2021 - 03 - 01).replace_day(day).unwrap());
    let events = [
        event(one, "statement at 10:00"),
        event(two, "statement at 10:00"),
        event(two, "again at 14:00"),
        event(three, "outside the schedule"),
    ];
    let planned = Planned::of(&events);
    assert_eq!(planned.days[&one], Some(TEN));
    assert_eq!((planned.days[&two], planned.days[&three]), (None, None));
    assert_eq!(planned.minutes(), BTreeSet::from([TEN]));
    assert!(!planned.is_empty() && Planned::default().is_empty());
}

#[test]
fn the_hour_before_and_the_hour_from_it_on_stand_among_the_paths_of_the_same_minutes() {
    let play = play(1);
    let today = play.today.day.date;
    let events = [
        event(today, "statement at 14:00"),
        event(today - Duration::days(30), "statement at 10:00"),
        event(today - Duration::days(60), "statement at 09:50"),
    ];
    let planned = Planned::of(&events);
    let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let mut days = WholeDays::of(start).unwrap();
        assert_eq!((days.real.len(), days.paths[7].len()), (376, 376));
        assert!((0..=30).all(|at| days.real[at] == days.paths[7][at]));
        for at in 286..=345 {
            days.real[at] = days.real[285] + [0.0, 0.02][at % 2];
        }
        hours_seen(start, &days, &planned)
    });
    let found = found[0].found.clone().unwrap();
    let hours: Vec<_> = found
        .iter()
        .map(|hour| (hour.minute, hour.has_event))
        .collect();
    assert_eq!(hours, [(TEN - 10, false), (TEN, false), (TWO, true)]);
    assert!(found[1].has_another && !found[2].has_another);
    let before = [0, 1, 2].map(|at| found[at].minutes_before);
    assert_eq!(before, [5, 15, 60]);
    let known = |at: usize| found[at].sizes.map(|size| size.is_some());
    assert_eq!(
        [known(0), known(1), known(2)],
        [[false, true], [true, true], [true, true]]
    );
    let [before, from_it_on] = found[2].sizes.map(Option::unwrap);
    assert!(before.under < before.of);
    assert_eq!((from_it_on.under, from_it_on.of), (160, 160));
    assert!(found[2].vix.iter().all(Option::is_some));
}

#[test]
fn an_event_is_set_beside_the_ten_nearest_days_that_have_none() {
    let day = |at: i64, has_event: bool, has_another: bool, under: usize| HourSeen {
        date: date!(2021 - 03 - 01) + Duration::days(at),
        minute: TEN,
        has_event,
        has_another,
        minutes_before: 15,
        sizes: [
            None,
            Some(Stands {
                under,
                alike: 0,
                of: 100,
            }),
        ],
        vix: [None, Some(at as f64)],
    };
    let mut seen: Vec<HourSeen> = (0..30).map(|at| day(at, false, false, 10)).collect();
    seen[15] = day(15, true, false, 90);
    seen[16] = day(16, false, true, 90);
    let told = hours_json(&seen);
    let span = |name: &str| told[name]["the_hour_from_it_on"].clone();
    assert_eq!(told["days"], json!(["2021-03-16"]));
    assert_eq!(told["days_by_minutes_before"], json!({"15": 1}));
    let (event, without) = (span("with_an_event"), span("the_nearest_without_one"));
    assert_eq!(
        (&event["size"]["days"], &event["size"]["found"]),
        (&json!(1), &json!(1.0))
    );
    assert_eq!(
        (&without["size"]["days"], &without["size"]["found"]),
        (&json!(10), &json!(0.0))
    );
    let mean = without["india_vix_changed_by_log"].as_f64().unwrap();
    let by_hand = (10 + 11 + 12 + 13 + 14 + 17 + 18 + 19 + 20) as f64;
    assert!((mean - (by_hand + 9.0) / 10.0).abs() < 1e-12, "{mean}");
    assert_eq!(hours_json(&[]), json!("no events given"));
}
