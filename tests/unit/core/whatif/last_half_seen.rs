use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::last_half::tests::month;
use crate::whatif::price::tests::play;
use time::macros::date;

fn day(real: f64, drawn: f64) -> HalfSeen {
    HalfSeen {
        date: date!(2022 - 07 - 28),
        real,
        drawn,
        livelier: 1.25,
    }
}

#[test]
fn a_monthly_expiry_s_last_half_hour_is_measured_beside_its_own_paths() {
    let (month, weekly) = (month(2.0), play(0));
    let held = month.into_play();
    let mut found = Vec::new();
    asked(
        (&held, &held.today),
        REMEMBERS,
        &[HALF_START, 300],
        |start| {
            found.push((half_seen(start), start.behind.last_half.clone().unwrap()));
        },
    );
    assert_eq!(found[1].0, None);
    let (seen, half) = (found[0].0.clone().unwrap(), &found[0].1);
    let logs = &held.today.logs[HALF_START..];
    let squares: f64 = logs.windows(2).map(|two| (two[1] - two[0]).powi(2)).sum();
    let behind = held.world.behind(held.today.day, REMEMBERS);
    let real = squares.sqrt() / behind.usual(0.14, (HALF_START, 375));
    assert!((seen.real / real - 1.0).abs() < 0.01, "{seen:?} {real}");
    let ratio = seen.drawn / seen.real;
    assert!(0.7 < ratio && ratio < 2.5, "{ratio}");
    assert_eq!(
        (seen.date, seen.livelier),
        (held.today.day.date, half.livelier)
    );
    asked(
        (&weekly, &weekly.today),
        REMEMBERS,
        &[HALF_START],
        |start| {
            assert_eq!(half_seen(start), None);
        },
    );
}

#[test]
fn the_mark_holds_where_whole_days_redrawn_hold_1_and_never_on_a_few_days() {
    let of = |days: usize, times: f64| -> Vec<HalfSeen> {
        let each = (0..days).map(|at| day(times * (0.7 + 0.2 * (at % 4) as f64), 1.0));
        each.collect()
    };
    let (passes, report) = half_holds(&of(40, 1.0));
    assert!(passes && report["word"].is_null(), "{report}");
    let near = |value: &Value, wanted: f64| (value.as_f64().unwrap() - wanted).abs() < 1e-9;
    assert!(near(&report["real_over_drawn"], 1.0));
    assert!(near(&report["real_over_drawn_at_every_day_s_size"], 1.25));
    let range: [f64; 2] = serde_json::from_value(report["in_90_of_100_redraws"].clone()).unwrap();
    assert!(0.93 < range[0] && range[0] < 0.97 && 1.03 < range[1] && range[1] < 1.07);
    assert!(!half_holds(&of(40, 1.2)).0 && !half_holds(&of(40, 0.8)).0);
    let (passes, report) = half_holds(&of(19, 1.0));
    assert_eq!((passes, &report["word"]), (false, &json!("few_days")));
    let (passes, report) = half_holds(&[]);
    assert!(!passes && report["real_over_drawn"].is_null());
}
