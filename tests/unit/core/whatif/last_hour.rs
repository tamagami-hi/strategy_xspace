use super::*;
use time::macros::date;

const U: f64 = 0.01;
const DAY: Date = date!(2021 - 03 - 04);

fn day(stood: f64, moves: f64, lively: f64) -> Vec<f64> {
    let hour = |at: usize| {
        let since = at as f64 - STANDS_AT as f64;
        stood + moves * since / 60.0 + lively * [0.0, 1e-4][at % 2]
    };
    let morning = |at: usize| stood * at as f64 / STANDS_AT as f64;
    let each = (0..=CLOSES_AT).map(|at| {
        if at < STANDS_AT {
            morning(at)
        } else {
            hour(at)
        }
    });
    each.collect()
}

#[test]
fn a_day_whose_index_ends_before_the_close_has_no_last_hour() {
    let whole = day(1.2 * U, 0.002, 1.0);
    let paths = vec![whole.clone(); 120];
    assert!(seen(whole.clone(), paths.clone()).is_some());
    let mut short = whole.clone();
    short.truncate(361);
    assert_eq!(seen(short, paths.clone()), None);
    let mut halted = whole.clone();
    halted[350..].fill(f64::NAN);
    assert_eq!(seen(halted.clone(), paths.clone()), None);
    let mut some = paths;
    some.push(halted);
    assert_eq!(seen(whole, some).unwrap().alike, 120);
}

fn seen(real: Vec<f64>, paths: Vec<Vec<f64>>) -> Option<LastHourSeen> {
    let days = WholeDays {
        usual: U,
        real,
        paths,
    };
    last_hour_seen(DAY, &days, 0)
}

#[test]
fn a_day_is_held_against_the_paths_that_stood_as_far_to_the_same_side() {
    let mut paths = vec![day(0.005, 0.001, 9.0); 70];
    paths.extend(vec![day(-0.011, 0.001, 9.0); 70]);
    paths.extend(vec![day(0.012, -0.002, 1.0); 80]);
    paths.extend(vec![day(0.02, 0.002, 3.0); 40]);
    let found = seen(day(0.011, 0.001, 2.0), paths.clone()).unwrap();
    assert_eq!(
        (found.is_far, found.way, found.alike),
        (true, Way::Rise, 120)
    );
    let stands = found.stands.unwrap();
    assert_eq!((stands.under, stands.of), (80, 120));
    assert!(found.goes_on && (found.paths_go_on - 1.0 / 3.0).abs() < 1e-12);
    let near = seen(day(0.009, -0.001, 2.0), paths.clone()).unwrap();
    assert_eq!((near.is_far, near.alike, near.stands), (false, 70, None));
    assert!(!near.goes_on);
    assert_eq!(seen(day(0.011, 0.001, 2.0)[..350].to_vec(), paths), None);
}

#[test]
fn each_kind_of_day_and_each_side_has_its_own_marks() {
    let one = |kind: usize, way: Way, under: usize| LastHourSeen {
        date: DAY,
        kind,
        is_far: true,
        way,
        alike: 200,
        stands: Some(Stands {
            under,
            alike: 0,
            of: 200,
        }),
        goes_on: true,
        paths_go_on: 0.5,
    };
    let days: Vec<LastHourSeen> = (0..60)
        .flat_map(|at| [one(0, Way::Rise, 3 * at), one(2, Way::Fall, 190)])
        .collect();
    let told = last_hour_json(&days, 141);
    assert_eq!(told["days_without_a_whole_last_hour"], json!(21));
    let marks = |kind: &str| told[kind].as_array().unwrap().clone();
    assert_eq!(marks("weekly_expiry").len(), 8);
    assert!(
        marks("weekly_expiry")
            .iter()
            .all(|mark| mark["days"] == json!(0))
    );
    let monthly = &marks("monthly_expiry")[0];
    assert_eq!(
        (&monthly["group"], &monthly["found"]),
        (&json!("below"), &json!(60.0))
    );
    assert_eq!(monthly["passes"], json!(false));
    let plain = &marks("no_expiry")[2..4];
    assert_eq!(
        (&plain[0]["days"], &plain[0]["passes"]),
        (&json!(60), &json!(true))
    );
    assert_eq!(
        (&plain[1]["found"], &plain[1]["passes"]),
        (&json!(60.0), &json!(false))
    );
}
