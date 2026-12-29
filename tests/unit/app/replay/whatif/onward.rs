use super::*;
use crate::replay::whatif::engine::tests::{LATE, draw, known_at, setting};
use crate::replay::whatif::engine::{Of, charts, each_of};
use crate::replay::whatif::installed::tests::Ready;
use crate::replay::whatif::whatif_files::strikes;
use std::sync::Arc;

#[test]
fn a_kept_path_set_on_the_present_starts_in_every_chart_where_the_picture_does() {
    let ready = Ready::shared();
    let setting = setting(&ready, 1);
    let at = |minute: u64| Arc::new(known_at(&ready, minute));
    let kept = draw(&ready.installed, &setting, at(LATE - 25)).unwrap();
    let wanted = [7, 1_999, 640];
    let strike = strikes()[24];
    let asked = [
        Of::Spot,
        Of::AtmIv,
        Of::FuturesGap,
        Of::AtmStraddle,
        Of::HeldStraddle,
        Of::Straddle(strike),
        Of::Call(strike),
        Of::Put(strikes()[20]),
    ];
    for minute in LATE - 10..=LATE {
        let now = draw(&ready.installed, &setting, at(minute)).unwrap();
        let which = (&kept.paths, &wanted[..]);
        let paths = onward_from(&ready.installed, &setting, &now.known, which).unwrap();
        for (of, chart) in charts(&ready.installed, &setting, &now, &asked) {
            let start = chart.unwrap().edges.middle[0];
            let found = each_of(&ready.installed, &setting, (&now.known, &paths), of);
            let found = found.unwrap();
            assert!(found.iter().all(|path| path.len() == now.paths.minutes()));
            let starts: Vec<f32> = found.iter().map(|path| path[0]).collect();
            assert_eq!(starts, [start; 3], "{minute} {of:?}");
        }
    }
}
