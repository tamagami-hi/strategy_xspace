use super::tests::{Scene, as_made, near, scene};
use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::last_half::tests::month;
use crate::whatif::monthly::is_monthly;
use serde_json::json;
use time::macros::date;

#[test]
fn only_a_gap_well_beyond_the_usual_night_is_told_with_those_the_same_way() {
    let opened = |by: f64| {
        scene(1, 140, move |days, today| {
            for day in days.iter_mut() {
                day.logs[375] = day.logs[0];
            }
            for (at, gap) in [(40, 0.03), (60, -0.03), (80, 0.02), (90, 0.001)] {
                days[at].logs.iter_mut().for_each(|log| *log += gap);
                days[at].logs[375] -= gap;
            }
            today.logs.iter_mut().for_each(|log| *log += by);
        })
    };
    let up = opened(0.02);
    let told = up.one(30, &[], Kind::LargeGap);
    near(
        told.gap.map(|gap| gap.percent),
        100.0 * (0.02_f64.exp() - 1.0),
    );
    assert!(told.gap.unwrap().times_usual > 1.5);
    let named: Vec<Date> = told.days.iter().map(|day| day.day).collect();
    assert_eq!(named, [80, 40].map(|at| up.dates[at]));
    near(told.days[1].percent, 100.0 * (0.03_f64.exp() - 1.0));
    assert_eq!(told.stretches[0].by, By::Close);
    assert_eq!(told.at_ts, Some(up.ts(0)));
    let down = opened(-0.02).one(30, &[], Kind::LargeGap);
    assert_eq!(down.days.len(), 1);
    let kinds = |scene: Scene| scene.told(&scene.drawn(30), &[]);
    let quiet = kinds(opened(0.002));
    assert!(quiet.iter().all(|told| told.kind != Kind::LargeGap));
}

#[test]
fn an_expiry_day_is_told_by_its_hour_and_by_its_sort() {
    let kinds = |scene: &Scene, at: usize| -> Vec<Kind> {
        let told = scene.told(&scene.drawn(at), &[]).into_iter();
        let told = told.map(|told| told.kind);
        told.filter(|kind| *kind != Kind::FewDays).collect()
    };
    let monthly = scene(0, 147, as_made);
    assert_eq!(monthly.dates[147], date!(2022 - 07 - 27));
    assert_eq!(kinds(&monthly, 30), [Kind::MonthlyExpiry]);
    let both = [Kind::MonthlyExpiry, Kind::LastHourOfExpiry];
    assert_eq!(kinds(&monthly, 315), both);
    assert_eq!(kinds(&monthly, 345), [Kind::LastHalfHourOfExpiry]);
    let weekly = scene(0, 140, as_made);
    assert_eq!(kinds(&weekly, 314), []);
    assert_eq!(kinds(&weekly, 315), [Kind::LastHourOfExpiry]);
    assert_eq!(kinds(&scene(1, 147, as_made), 345), []);
    let day = monthly.one(30, &[], Kind::MonthlyExpiry);
    assert_eq!(
        (day.is_monthly, day.at_ts),
        (Some(true), Some(monthly.ts(345)))
    );
    assert_eq!(day.stretches[0].from_ts, monthly.ts(345));
    let hour = weekly.one(320, &[], Kind::LastHourOfExpiry);
    assert_eq!(
        (hour.is_monthly, hour.at_ts),
        (Some(false), Some(weekly.ts(315)))
    );
    assert_eq!(hour.stretches[0].from_ts, weekly.ts(320));
    let half = weekly.one(345, &[], Kind::LastHalfHourOfExpiry);
    assert_eq!(weekly.behind.alike().len(), 33);
    assert_eq!(half.earlier.days, 26);
    assert_eq!(
        monthly
            .one(345, &[], Kind::LastHalfHourOfExpiry)
            .earlier
            .days,
        7
    );
}

#[test]
fn few_days_are_named_the_nearest_in_india_vix_first() {
    let few = scene(1, 140, |days, _| {
        days[8].vix = 14.01;
        days[4].vix = 13.0;
        for at in (12..days.len()).step_by(4) {
            days[at].vix = 13.5;
        }
        days[0].vix = 80.0;
    });
    let told = few.one(30, &[], Kind::FewDays);
    assert_eq!(told.earlier.days, few.behind.alike().len() - 1);
    assert_eq!(told.days[0].day, few.dates[8]);
    assert_eq!((told.days.len(), told.days[1].day), (NAMED, few.dates[128]));
    assert!(told.days.iter().all(|day| day.went.is_empty()));
    assert_eq!(told.missing["stretches"], "the_paths_are_made_of_them");
    assert_eq!((told.drawn_from, told.quarter_hour), (None, None));
    let many = scene(3, 160, as_made);
    assert!(many.behind.alike().len() >= FEW_PAST_DAYS);
    assert_eq!(many.told(&many.drawn(30), &[]), []);
}

#[test]
fn the_last_half_hour_of_a_monthly_day_borrows_from_every_day_and_has_no_few() {
    let has_few = |scene: &Scene, at: usize| {
        let mut told = scene.told(&scene.drawn(at), &[]).into_iter();
        told.any(|told| told.kind == Kind::FewDays)
    };
    let monthly = scene(0, 167, as_made);
    assert_eq!(is_monthly(Index::Nifty, monthly.dates[167]), Some(true));
    assert!(monthly.behind.alike().len() < FEW_PAST_DAYS);
    assert!(has_few(&monthly, 344) && !has_few(&monthly, 345));
    let weekly = scene(0, 160, as_made);
    assert!(has_few(&weekly, 345));
}

#[test]
fn a_halt_names_the_days_that_stood_as_far_from_the_evening_before() {
    let scene = scene(1, 140, |days, _| {
        let evening = days[44].logs[375];
        days[45].logs[200] = evening - 0.12;
        let evening = days[64].logs[375];
        days[65].logs[200] = evening - 0.09;
    });
    let (known, mut paths) = scene.drawn(30);
    let halts = |told: Vec<Explained>| told.into_iter().find(|told| told.kind == Kind::Halt);
    assert_eq!(
        halts(scene.told(&(known.clone(), paths.clone()), &[])),
        None
    );
    paths.halted = 2;
    let told = halts(scene.told(&(known, paths), &[])).unwrap();
    assert_eq!((told.earlier.days, told.days[0].day), (1, scene.dates[45]));
    near(told.days[0].percent, 100.0 * (1.0 - (-0.12_f64).exp()));
    assert_eq!(told.missing["stretches"], "nothing_is_drawn_after");
}

#[test]
fn the_answer_has_the_names_the_page_reads() {
    let explained = Explained {
        kind: Kind::LastHalfHourOfExpiry,
        at_ts: Some(1),
        is_monthly: Some(false),
        gap: None,
        earlier: EarlierDays {
            days: 1,
            not_read: 2,
            without_a_minute: 0,
        },
        drawn_from: Some(DrawnFrom { days: 4, such: 1 }),
        quarter_hour: None,
        stretches: vec![Stretch {
            by: By::QuarterHour,
            from_ts: 2,
            to_ts: 3,
            drawn_percent: Some(0.5),
            days: 1,
            further: 1,
            middle_times: None,
            furthest_times: Some(1.5),
        }],
        days: vec![DayOfItsKind {
            day: date!(2022 - 02 - 10),
            at_ts: None,
            words: None,
            percent: None,
            went: vec![
                Some(Went {
                    percent: 0.75,
                    times: Some(1.5),
                }),
                None,
            ],
        }],
        missing: BTreeMap::from([("middle_times", "fewer_than_three_days")]),
    };
    let expected = json!({
        "kind": "last_half_hour_of_expiry",
        "at_ts": 1,
        "is_monthly": false,
        "gap": null,
        "earlier": {"days": 1, "not_read": 2, "without_a_minute": 0},
        "drawn_from": {"days": 4, "such": 1},
        "quarter_hour": null,
        "stretches": [{
            "by": "quarter_hour", "from_ts": 2, "to_ts": 3, "drawn_percent": 0.5,
            "days": 1, "further": 1, "middle_times": null, "furthest_times": 1.5
        }],
        "days": [{
            "day": "2022-02-10", "at_ts": null, "words": null, "percent": null,
            "went": [{"percent": 0.75, "times": 1.5}, null]
        }],
        "missing": {"middle_times": "fewer_than_three_days"}
    });
    assert_eq!(serde_json::to_value(explained).unwrap(), expected);
}

#[test]
fn a_monthly_expiry_s_last_half_hour_names_the_days_that_lend_to_it() {
    let month = month(2.0).into_play();
    let scene = Scene {
        table: month.world.table(),
        behind: month.world.behind(month.today.day, REMEMBERS),
        dates: Vec::new(),
        world: month.world,
        today: month.today,
    };
    let alike = scene.behind.alike().len();
    let before = scene.one(320, &[], Kind::LastHourOfExpiry);
    assert_eq!(before.drawn_from.unwrap().days, alike);
    let monthly = scene.one(320, &[], Kind::MonthlyExpiry).drawn_from.unwrap();
    assert_eq!(monthly.such, 6);
    assert!(monthly.days > 2 * alike, "{monthly:?} {alike}");
    let after = scene.one(350, &[], Kind::LastHalfHourOfExpiry);
    assert_eq!(after.drawn_from.unwrap().days, monthly.days);
}
