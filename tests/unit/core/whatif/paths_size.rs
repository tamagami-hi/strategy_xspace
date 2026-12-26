use super::tests::{drawn, one_day_lent};
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{left, made_day};
use time::macros::date;

const PLAIN: Form = Form {
    run: 60,
    remembers: false,
    one_size: false,
};

#[test]
fn a_form_that_asks_the_size_once_asks_it_for_the_rest_of_the_day() {
    let drawn = one_day_lent(0.0);
    let logs = &drawn.today.logs[..=60];
    let size = |run: usize, remembers: bool| {
        let form = Form {
            run,
            remembers,
            ..PLAIN
        };
        let behind = drawn.world.behind(drawn.today.day, form);
        behind.size(logs, 60, 0.14)
    };
    let whole = size(375, true);
    assert_eq!([size(60, false), size(120, false)], [whole; 2]);
    let [short, long] = [60, 120].map(|run| size(run, true));
    assert!(short != whole && long != whole && short != long);
}

#[test]
fn a_path_that_keeps_one_size_is_as_large_as_its_first_day_was_for_the_rest_of_the_day() {
    let drawn = drawn(|at, bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        let wild = [0.6, 1.0, 1.7][at % 3];
        (at % 2 == 1).then(|| made_day(day, bell, (wild, 0.0, 0.1)))
    });
    let sizes = |one_size: bool| {
        let form = Form { one_size, ..PLAIN };
        let (behind, paths) = (
            drawn.world.behind(drawn.today.day, form),
            drawn.paths(60, form),
        );
        let logs = &drawn.today.logs[..=60];
        let expected = behind.size(logs, 60, 0.14);
        let beside = (0..paths.count).map(|path| {
            let levels = paths.spots().path(path);
            let logs = levels.iter().map(|level| f64::from(*level).ln());
            let logs: Vec<f64> = logs.collect();
            let squares = logs.windows(2).map(|two| (two[1] - two[0]).powi(2));
            let size = squares.sum::<f64>().sqrt() / behind.usual(1.0, (60, 375));
            let first = &behind.alike()[paths.runs[0].taken[path] as usize];
            let walk = behind.walk(first);
            let then = behind.of_the_rest(first, 60).unwrap();
            let own = behind.size(&walk.logs()[..=60], 60, 0.14);
            (size / expected, then / own)
        });
        beside.collect::<Vec<(f64, f64)>>()
    };
    let kept = sizes(true);
    for (size, first) in &kept {
        assert!((size / first - 1.0).abs() < 0.02, "{size} {first}");
    }
    let spread = |of: &[(f64, f64)]| {
        let logs: Vec<f64> = of.iter().map(|(size, _)| size.ln()).collect();
        let mean = logs.iter().sum::<f64>() / logs.len() as f64;
        (logs.iter().map(|log| (log - mean).powi(2)).sum::<f64>() / logs.len() as f64).sqrt()
    };
    assert!(spread(&kept) > 1.5 * spread(&sizes(false)));
}
