use super::*;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::RULE;
use crate::whatif::errors::Dialled;
use crate::whatif::luck::{Stands, miss};
use crate::whatif::mover::tests::{WEIGHT, beside, day_of, lively};
use crate::whatif::paths::bent;
use crate::whatif::paths::tests::Drawn;
use crate::whatif::shares::MoverMinute;
use crate::whatif::walk::tests::Bell;

pub const FROM: usize = 30;
const FORM: Form = Form {
    remembers: true,
    ..Form::plain(60)
};

pub struct Held {
    pub made: Drawn,
    pub behind: Behind,
    pub known: Known,
    pub paths: Paths,
    pub rows: Vec<MoverMinute>,
    pub mover: Mover,
    pub learnt: Learnt,
    weight: f64,
}

fn with(made: &Drawn, rows: &[MoverMinute]) -> Mover {
    Mover::of("A", rows, &made.world.table())
}

pub fn held(own: f64) -> Held {
    weighing(own, WEIGHT)
}

fn weighing(own: f64, weight: f64) -> Held {
    let made = lively();
    let mut rows = beside(&made.world, own, &mut Bell::new(5));
    let today = day_of(made.today.day.date, &made.today.logs);
    rows.extend(today.into_iter().map(|row| MoverMinute {
        weight: Some(weight),
        ..row
    }));
    let mover = with(&made, &rows);
    let behind = made.world.behind(made.today.day, FORM);
    let learnt = Learnt::of(&hours_then(&behind, &mover)).unwrap();
    Held {
        known: made.world.known(&made.today, FROM),
        paths: made.paths(FROM, FORM),
        behind,
        rows,
        mover,
        learnt,
        weight,
        made,
    }
}

impl Held {
    pub fn given(&self, mover: &Mover, moved: f64) -> Result<Given, Refused> {
        let asked = (mover, Some(&self.learnt));
        given((&self.known, &self.behind), &self.paths, asked, moved)
    }

    fn own_of(&self, path: usize) -> Option<[f64; 2]> {
        let mut sums = [0.0; 2];
        let logs: Vec<f64> = (0..=HOUR)
            .map(|minute| f64::from(self.paths.spot(minute)[path]).ln())
            .collect();
        for taken in self.paths.runs.iter().take(2) {
            let (began, ended) = (taken.run.from, taken.run.to.min(FROM + HOUR));
            let place = taken.taken[path] as usize;
            let then = self.behind.lenders(taken.run)[place].walk;
            let then = &self.made.world.days[then];
            let net = then.logs[ended] - then.logs[began];
            let times = (logs[ended - FROM] - logs[began - FROM]) / net;
            let relative = self.mover.relative_size(then.day.date)?;
            let moved = self.mover.moved(then.day.date, (began, ended)).unwrap();
            sums[0] += times * moved / relative;
            sums[1] += times * (net - WEIGHT * moved);
        }
        let today = self.mover.relative_size(self.known.date()).unwrap();
        let others = (1.0 - self.weight) / (1.0 - WEIGHT);
        Some([sums[0] * today, sums[1] * others])
    }
}

#[test]
fn what_comes_along_bends_beyond_two_usual_hours_and_its_spread_grows_with_the_move() {
    let hour = |at: usize| {
        let moved = match at % 50 {
            10 | 35 => [-4.0, 4.0][at % 2],
            of => [-1.0, -0.5, 0.0, 0.5, 1.0][of % 5],
        };
        let level = 0.4 * moved + if moved > 3.9 { 0.1 } else { 0.0 };
        let sign = if (at / 50).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        Hour {
            moved,
            rest: level + sign * (0.5 + 0.1 * moved.abs()),
        }
    };
    let hours: Vec<Hour> = (0..1_500).map(hour).collect();
    let learnt = Learnt::of(&hours).unwrap();
    let squares: f64 = hours.iter().map(|hour| hour.moved.powi(2)).sum();
    assert!((learnt.usual - (squares / 1_500.0).sqrt()).abs() < 1e-9);
    assert!(learnt.usual > 0.9 && learnt.usual < 1.2);
    let along = [1.0, 4.0, -4.0].map(|moved| learnt.comes_along(moved));
    for (found, by_hand) in along.into_iter().zip([0.4, 1.7, -1.6]) {
        assert!((found - by_hand).abs() < 1e-6, "{found}");
    }
    assert!((learnt.spread(3.0) - 0.8).abs() < 1e-6);
    assert_eq!(Learnt::of(&hours[..499]), None);
    let calmer: Vec<Hour> = hours
        .iter()
        .map(|hour| Hour {
            rest: 0.4 * hour.moved + (hour.rest - 0.4 * hour.moved) / (1.0 + hour.moved.abs()),
            ..*hour
        })
        .collect();
    let calmer = Learnt::of(&calmer).unwrap();
    assert_eq!(calmer.spread(3.0), calmer.spread(0.0));
}

#[test]
fn the_answer_on_a_path_is_what_a_count_by_hand_says() {
    let held = weighing(0.8, 2.0 * WEIGHT);
    let vix = held.known.india_vix().unwrap() / 100.0;
    let logs = today(&held.known).logs().to_vec();
    let unit = held.behind.unit((&logs, vix), (FROM, FROM + HOUR));
    let relative = held.mover.relative_size(held.known.date()).unwrap();
    let moved = 1.7 * held.learnt.usual * relative * unit;
    let found = held.given(&held.mover, moved).unwrap();
    assert!((found.usual_hours - 1.7).abs() < 1e-9);
    assert!((found.own_weight - 2.0 * WEIGHT * moved).abs() < 1e-15);
    let along = |units: f64| (1.0 - 2.0 * WEIGHT) * unit * held.learnt.comes_along(units);
    assert!((found.comes_along - along(moved / (relative * unit))).abs() < 1e-12);
    for (at, path) in found.wanted.iter().enumerate().take(40) {
        let [own, rest] = held.own_of(*path).unwrap();
        let units = own / (relative * unit);
        let spread = |units: f64| held.learnt.spread(units);
        let narrower = spread(moved / (relative * unit)) / spread(units);
        let answer = found.own_weight + found.comes_along + (rest - along(units)) * narrower;
        let came = found.ends[at] + found.by[at];
        assert!((came - answer).abs() < 2e-6, "{path}: {came} {answer}");
    }
}

#[test]
fn a_bent_path_starts_where_it_did_arrives_at_its_answer_and_keeps_its_past_days() {
    let held = held(0.8);
    let found = held.given(&held.mover, 0.004).unwrap();
    let around = (&held.known, &held.behind, &RULE as &dyn Dialled);
    let paths = bent(around, &held.paths, &found).unwrap();
    let before = held.paths.only(&found.wanted);
    assert_eq!(paths.count, found.wanted.len());
    assert_eq!(paths.spot(0), before.spot(0));
    let days = |paths: &Paths| -> Vec<Vec<u32>> {
        paths.runs.iter().map(|run| run.taken.clone()).collect()
    };
    assert_eq!(days(&paths), days(&before));
    let log = |paths: &Paths, minute: usize, path: usize| {
        let of = |minute: usize| f64::from(paths.spot(minute)[path]);
        (of(minute) / of(0)).ln()
    };
    for path in 0..paths.count {
        let answer = found.ends[path] + found.by[path];
        assert!((log(&paths, HOUR, path) - answer).abs() < 1e-6);
        let part = (log(&paths, 20, path) - log(&before, 20, path)) / found.by[path];
        assert!(
            found.by[path].abs() < 1e-4 || (0.1..0.9).contains(&part),
            "{part}"
        );
    }
    let nothing = Given {
        by: vec![0.0; found.by.len()],
        ..found
    };
    let same = bent(around, &held.paths, &nothing).unwrap();
    let last = same.minutes() - 1;
    let near = |one: &[f32], other: &[f32]| {
        let mut both = one.iter().zip(other);
        both.all(|(one, other)| (one / other - 1.0).abs() < 2e-6)
    };
    assert!(near(same.spot(last), before.spot(last)));
    assert!(near(same.height(last), before.height(last)));
}

#[test]
fn nothing_from_the_day_asked_about_or_later_changes_the_answer() {
    let held = held(0.8);
    let found = held.given(&held.mover, 0.004).unwrap();
    let date = held.known.date();
    let mut rows = held.rows.clone();
    for row in rows.iter_mut().filter(|row| row.date >= date) {
        row.level = Some(1.0 + f64::from(row.minute % 7));
    }
    let changed = with(&held.made, &rows);
    assert_eq!(
        hours_then(&held.behind, &changed),
        hours_then(&held.behind, &held.mover)
    );
    assert_eq!(held.given(&changed, 0.004), Ok(found.clone()));
    for row in rows.iter_mut().filter(|row| row.date < date) {
        row.level = row
            .level
            .map(|level| level * 1.0001_f64.powi(i32::from(row.minute % 7)));
    }
    assert_ne!(held.given(&with(&held.made, &rows), 0.004), Ok(found));
}

#[test]
fn how_far_one_may_ask_is_told_in_the_share_s_own_move() {
    let held = held(0.8);
    let asked = |from: usize, learnt: Option<&Learnt>| {
        reach((&held.known, &held.behind), from, (&held.mover, learnt))
    };
    let told = asked(FROM, Some(&held.learnt)).unwrap();
    assert_eq!(told.weight, held.weight);
    let one = held.given(&held.mover, told.usual).unwrap();
    assert!((one.usual_hours - 1.0).abs() < 1e-9);
    assert!((told.furthest / told.usual - 4.0).abs() < 1e-9);
    assert!(held.given(&held.mover, 0.9999 * told.furthest).is_ok());
    let beyond = held.given(&held.mover, -1.0001 * told.furthest);
    assert_eq!(beyond, Err(Refused::BeyondTested));
    assert_eq!(asked(LATEST + 1, Some(&held.learnt)), Err(Refused::TooLate));
    assert_eq!(asked(FROM, None), Err(Refused::TooFewHours));
}

#[test]
fn a_question_beyond_what_was_tested_or_without_prices_or_weight_is_refused_by_name() {
    let held = held(0.8);
    let one = held.given(&held.mover, 0.001).unwrap().usual_hours;
    let hours = |hours: f64| held.given(&held.mover, 0.001 * hours / one);
    assert!(hours(3.9999).is_ok() && hours(-3.9999).is_ok());
    assert_eq!(hours(4.0001), Err(Refused::BeyondTested));
    let banks = Mover::of(BANKS, &held.rows, &held.made.world.table());
    let of_the_banks = |hours: f64| held.given(&banks, 0.001 * hours / one);
    assert!(of_the_banks(-2.9999).is_ok());
    assert_eq!(of_the_banks(-3.0001), Err(Refused::BeyondTested));
    let changed = |change: &dyn Fn(usize, &mut MoverMinute)| {
        let mut rows = held.rows.clone();
        let day = |at: usize| at / 376;
        rows.iter_mut()
            .enumerate()
            .for_each(|(at, row)| change(day(at), row));
        held.given(&with(&held.made, &rows), 0.001)
    };
    let last = held.made.world.days.len();
    let unlisted = changed(&|day, row| {
        if day == last {
            row.weight = None;
        }
    });
    assert_eq!(unlisted, Err(Refused::NoWeight));
    let lately = changed(&|day, row| {
        if day + 8 > last {
            row.level = None;
        }
    });
    assert_eq!(lately, Err(Refused::NoPrices));
    let few = changed(&|day, row| {
        if day < last - 20 && day % 3 > 0 {
            row.level = None;
        }
    });
    assert_eq!(few, Err(Refused::NoPrices));
    let some = changed(&|day, row| {
        if day == last / 2 {
            row.level = None;
        }
    });
    let left = some.unwrap().wanted.len();
    assert!(
        left < held.paths.count && 2 * left > held.paths.count,
        "{left}"
    );
    let nothing = given(
        (&held.known, &held.behind),
        &held.paths,
        (&held.mover, None),
        0.001,
    );
    assert_eq!(nothing, Err(Refused::TooFewHours));
}

#[test]
fn on_markets_that_are_its_own_paths_the_move_of_a_share_narrows_and_another_s_does_not() {
    let held = held(0.8);
    let seen = |known_of: &dyn Fn(usize) -> usize| {
        let (mut within, mut misses, mut asked) = (0, [0.0; 2], 0);
        for path in 0..held.paths.count {
            let own = held.own_of(path).and(held.own_of(known_of(path)));
            let found = own.and_then(|[own, _]| held.given(&held.mover, own).ok());
            let Some(found) = found else {
                continue;
            };
            let place = found
                .wanted
                .iter()
                .position(|wanted| *wanted == path)
                .unwrap();
            let real = found.ends[place];
            let mut ends: Vec<f64> = found
                .ends
                .iter()
                .zip(&found.by)
                .map(|(a, b)| a + b)
                .collect();
            let mut before = found.ends.clone();
            ends.remove(place);
            before.remove(place);
            within += usize::from(Stands::among(ends.iter().copied(), real).is_within(20));
            misses[0] += miss(&mut ends, real);
            misses[1] += miss(&mut before, real);
            asked += 1;
        }
        (within as f64 / f64::from(asked), misses[0] / misses[1])
    };
    let (within, less) = seen(&|path| path);
    assert!(
        (0.84..0.96).contains(&within) && less < 0.8,
        "{within} {less}"
    );
    let (within, less) = seen(&|path| (path + 1) % 200);
    assert!(within < 0.84 && less > 1.1, "{within} {less}");
}
