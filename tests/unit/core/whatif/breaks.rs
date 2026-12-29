use super::*;
use time::macros::date;

const U: f64 = 0.01;

fn flat_with(change: impl Fn(usize) -> f64) -> Vec<f64> {
    let morning = |at: usize| [0.0, U, 0.0, 0.0][at % 4];
    let each = (0..=375).map(|at| if at <= 60 { morning(at) } else { change(at) });
    each.collect()
}

#[test]
fn a_break_counts_from_a_twentieth_beyond_the_range_and_fails_beyond_its_middle() {
    let up = |logs: &[f64]| first_break(logs, U, Way::Rise);
    let held = flat_with(|at| if at < 100 { 0.5 * U } else { 1.2 * U });
    let found = up(&held).unwrap();
    assert!(!found.failed && (found.away - 0.7).abs() < 1e-9);
    assert_eq!(first_break(&held, U, Way::Fall), None);
    let failed = flat_with(|at| match at {
        100 => 1.06 * U,
        150 => 0.5 * U,
        155 => 0.3 * U,
        _ => 0.9 * U,
    });
    let found = up(&failed).unwrap();
    let middle = 0.5;
    assert!(found.failed && (found.away - (0.9 - middle)).abs() < 1e-9);
    let short = flat_with(|at| if at < 100 { 0.5 * U } else { 1.04 * U });
    assert_eq!(up(&short), None);
    let late = |minute: usize| flat_with(move |at| if at < minute { 0.5 * U } else { 1.2 * U });
    assert!(up(&late(300)).is_some());
    assert_eq!(up(&late(301)), None);
    assert_eq!(up(&held[..150]), None);
}

#[test]
fn a_break_below_is_the_mirror_of_one_above() {
    let logs = flat_with(|at| {
        if at < 80 {
            0.5 * U
        } else {
            1.3 * U - at as f64 * 1e-5
        }
    });
    let turned: Vec<f64> = logs.iter().map(|log| -log).collect();
    let [above, below] = [(&logs, Way::Rise), (&turned, Way::Fall)]
        .map(|(logs, way)| first_break(logs, U, way).unwrap());
    assert_eq!(above.failed, below.failed);
    assert!((above.away - below.away).abs() < 1e-12);
}

fn days(real: Vec<f64>, paths: Vec<Vec<f64>>) -> WholeDays {
    WholeDays {
        usual: U,
        real,
        paths,
    }
}

#[test]
fn a_day_stands_among_its_own_paths_that_break_to_the_same_side() {
    let breaks = |to: f64| flat_with(move |at| if at < 100 { 0.5 * U } else { to * U });
    let calm = flat_with(|_| 0.5 * U);
    let failing = flat_with(|at| if at == 100 { 1.1 * U } else { 0.4 * U });
    let mut paths = vec![calm.clone(); 50];
    paths.extend(vec![failing; 60]);
    paths.extend((0..60).map(|at| breaks(1.1 + at as f64 / 100.0)));
    let seen = breaks_seen(
        date!(2021 - 03 - 04),
        &days(breaks(1.1 + 30.0 / 100.0), paths.clone()),
    );
    let [below, above] = seen.sides;
    assert_eq!((below.real, below.paths, below.of), (None, 0, 170));
    assert_eq!((above.paths, above.failed), (120, 60));
    let stands = above.stands.unwrap();
    assert_eq!((stands.under + stands.alike, stands.of), (91, 120));
    let few = breaks_seen(
        date!(2021 - 03 - 04),
        &days(breaks(1.1 + 30.0 / 100.0), paths[..149].to_vec()),
    );
    assert_eq!((few.sides[1].paths, few.sides[1].stands), (99, None));
    let told = breaks_json(&[seen, few]);
    let marks = told.as_array().unwrap();
    let of = |at: usize| (&marks[at]["what"], &marks[at]["group"], &marks[at]["days"]);
    assert_eq!(marks.len(), 6);
    assert_eq!(
        of(3),
        (&json!("the range is left"), &json!("above"), &json!(2))
    );
    assert_eq!(marks[3]["found"], json!(2.0));
    assert_eq!(
        of(4),
        (&json!("the break fails"), &json!("above"), &json!(1))
    );
    assert_eq!(marks[4]["found"], json!(0.0));
    assert_eq!(marks[5]["found"], json!(1.0));
}

#[test]
fn a_right_tool_s_days_pass_and_days_that_fail_more_often_do_not() {
    let of = |real: f64| {
        let days = (0..400).map(move |at| ((at as f64 * 0.618) % 1.0 < real, 0.4));
        as_often(("trap", "the break fails", "above"), days).passes
    };
    assert!(of(0.4) && !of(0.55) && !of(0.25));
    let stands = |under: usize| Stands {
        under,
        alike: 0,
        of: 100,
    };
    let name = ("trap", "further on after an hour", "above");
    let even: Vec<Stands> = (0..100).map(stands).collect();
    assert!(above_the_middle(name, &even).passes);
    assert!(!above_the_middle(name, &vec![stands(80); 100]).passes);
}
