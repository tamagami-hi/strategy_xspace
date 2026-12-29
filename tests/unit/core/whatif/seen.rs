use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::EVERY_DAY;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::{Play, play};
use crate::whatif::ranges::past_days;
use crate::whatif::walk::tests::Bell;

pub(crate) const START: usize = 300;
const MINUTES: usize = 75;
const PATHS: usize = 200;

pub(crate) struct Made {
    known: Known,
    behind: Behind,
    pub bell: Bell,
}

fn ln_level(log: f64) -> f32 {
    (25_000.0 * log.exp()) as f32
}

impl Made {
    pub fn new() -> Self {
        let Play { world, today } = play(1);
        Self {
            known: world.known(&today, START),
            behind: world.behind(today.day, REMEMBERS),
            bell: Bell::new(4),
        }
    }

    pub fn way(&mut self, down: f64, up: f64) -> Vec<f32> {
        let mut log = 0.0;
        let mut levels = vec![ln_level(0.0)];
        for _ in 0..MINUTES {
            let step = 0.0003 * self.bell.drawn();
            log += step * if step < 0.0 { down } else { up };
            levels.push(ln_level(log));
        }
        levels
    }

    pub fn liveliness(&mut self) -> f64 {
        (0.35 * self.bell.drawn()).exp()
    }

    pub fn paths(&mut self, of: impl Fn(&mut Self) -> f64) -> Paths {
        let ways: Vec<Vec<f32>> = (0..PATHS)
            .map(|_| {
                let lively = of(self);
                self.way(lively, lively)
            })
            .collect();
        let spots: Vec<f32> = (0..=MINUTES)
            .flat_map(|at| ways.iter().map(move |way| way[at]))
            .collect();
        let blank = vec![1.0; spots.len()];
        Paths::of(START, PATHS, [spots, blank.clone(), blank])
    }

    pub fn seen(&self, paths: &Paths, way: Vec<f32>) -> Seen {
        seen(&self.known, &self.behind, paths, &RealWay::along(way)).unwrap()
    }
}

#[test]
fn a_day_beside_its_paths_is_what_a_count_by_hand_says() {
    let mut made = Made::new();
    let paths = made.paths(Made::liveliness);
    let way = made.way(3.0, 3.0);
    let seen = made.seen(&paths, way.clone());
    assert_eq!((seen.start, seen.days_left), (START, 1));
    let [quarter, hour, close] = seen.ends.map(Option::unwrap);
    assert_eq!([quarter.minutes, hour.minutes, close.minutes], [15, 60, 75]);
    let spots = paths.spots();
    for at in [quarter, hour, close] {
        let real = way[at.minutes];
        let under = spots.at(at.minutes).iter().filter(|level| **level < real);
        assert_eq!((at.stands.under, at.stands.of), (under.count(), PATHS));
        let moved = |level: f32| (f64::from(level) / f64::from(way[0])).ln();
        let away = spots.at(at.minutes).iter();
        let away: f64 = away.map(|level| (moved(*level) - moved(real)).abs()).sum();
        let mut each: Vec<f64> = spots
            .at(at.minutes)
            .iter()
            .map(|level| moved(*level))
            .collect();
        assert!((at.miss - miss(&mut each, moved(real)) / at.usual).abs() < 1e-9);
        assert!(at.miss * at.usual < away / PATHS as f64);
        assert!(
            (at.usual - 0.14 / 250.0_f64.sqrt() * (at.minutes as f64 / 375.0).sqrt()).abs() < 1e-9
        );
        assert!((at.rivals[0] - bell_miss(at.usual, moved(real)) / at.usual).abs() < 1e-9);
    }
    let size = |levels: &[f32]| {
        let logs: Vec<f64> = levels.iter().map(|level| f64::from(*level).ln()).collect();
        whole(&logs)[4]
    };
    let smaller = (0..PATHS).filter(|path| size(&spots.path(*path)) < size(&way));
    assert_eq!(seen.whole[4].under, smaller.count());
    assert_eq!(seen.half_hours.len(), 3);
    let five = |from: usize| (f64::from(way[from + 5]) / f64::from(way[from])).ln().abs() / 0.14;
    let first: f64 = (0..6).map(|five_of| five(five_of * 5)).sum();
    assert!((seen.half_hours[0].real - first).abs() < 1e-9);
}

#[test]
fn a_time_that_falls_on_the_close_counts_once_and_a_day_that_halted_stands_beyond() {
    let mut made = Made::new();
    let paths = made.paths(|_| 1.0);
    let mut way = made.way(1.0, 1.0);
    for (at, level) in way.iter_mut().enumerate().skip(20) {
        *level = if at == 20 { 22_000.0 } else { f32::NAN };
    }
    let seen = made.seen(&paths, way);
    assert_eq!(seen.ended, Some(20));
    let [quarter, hour, close] = seen.ends.map(Option::unwrap);
    assert!(quarter.stands.is_within(EDGE));
    for at in [hour, close] {
        assert!(at.stands.is_below(EDGE) && at.stands.under == 0);
        assert!((at.real - (22_000.0_f64 / 25_000.0).ln()).abs() < 1e-5);
    }
    assert!(seen.fast_and_outside.real && seen.fast_and_outside.paths <= 0.02);
    let short = Paths::of(
        START,
        2,
        [
            (0..=60)
                .flat_map(|at| [25_000.0, 25_000.0 + at as f32])
                .collect(),
            vec![1.0; 122],
            vec![1.0; 122],
        ],
    );
    let way = vec![25_000.0; 61];
    let ends = made.seen(&short, way).ends;
    assert!(ends[1].is_none() && ends[2].unwrap().minutes == 60);
}

#[test]
fn a_picture_says_on_how_many_different_past_days_it_rests_index_and_smile_apart() {
    let play = play(1);
    let found = asked((&play, &play.today), EVERY_DAY, &[30], |start| {
        (start.paths.runs.clone(), day_seen(start).unwrap())
    });
    let (runs, seen) = found.into_iter().next().unwrap().found.unwrap();
    let least = |of: fn(&RunDrawn) -> f64| runs.iter().map(of).fold(f64::INFINITY, f64::min);
    let [index, smile] = [RunDrawn::different_days, RunDrawn::different_smile_days].map(least);
    assert_eq!((seen.fewest_days, seen.fewest_smile_days), (index, smile));
    assert!(index > 1.0 && index != smile);
    let told = past_days(&[seen]);
    let groups = told.as_object().unwrap().values();
    let mut groups = groups.filter(|group| !group["index"]["least"].is_null());
    let told = groups.next().unwrap();
    let of = |days: f64| serde_json::json!({"middle": days, "least": days});
    assert_eq!(told["different_days_drawn"], of(index));
    assert_eq!(told["different_smiles_drawn"], of(smile));
}
