use super::*;
use crate::archive::chain::columns::Side;
use crate::tables::SessionRow;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{
    MadeDay, REMEMBERS, RULE, VIX, World, height_at, left, made_day, others,
};
use crate::whatif::made::weekdays;
use crate::whatif::price::{Contract, Pricer};
use crate::whatif::walk::tests::Bell;
use time::Date;
use time::macros::{date, time};

const DICE: Dice = Dice {
    seed: 34,
    paths: 200,
    least_past_days: 1,
};

struct Drawn {
    world: World,
    today: MadeDay,
}

fn dates() -> Vec<Date> {
    weekdays(date!(2022 - 01 - 03), 150)
}

fn drawn(lent: impl Fn(usize, &mut Bell) -> Option<MadeDay>) -> Drawn {
    let (dates, mut bell) = (dates(), Bell::new(12));
    let mut days = others(&dates[..130], &mut bell);
    for at in 0..days.len() {
        if let Some(day) = lent(at, &mut bell) {
            let expiry = dates[at + 1];
            days[at] = MadeDay {
                day: left(dates[at], expiry, 1),
                ..day
            };
        }
    }
    let today = left(dates[140], dates[141], 1);
    Drawn {
        world: World::of(&dates, days),
        today: made_day(today, &mut bell, (1.0, 0.0, 0.0)),
    }
}

impl Drawn {
    fn paths(&self, at: usize, form: Form) -> Paths {
        let behind = self.world.behind(self.today.day, form);
        paths(&self.world.known(&self.today, at), &behind, &RULE, DICE).unwrap()
    }
}

fn one_day_lent(swing: f64) -> Drawn {
    let the_day = |at: usize, bell: &mut Bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        (at == 60).then(|| made_day(day, bell, (1.3, 0.1, swing)))
    };
    drawn(the_day)
}

fn steps(logs: &[f64]) -> Vec<f64> {
    logs.windows(2).map(|two| two[1] - two[0]).collect()
}

#[test]
fn a_day_on_which_trading_stood_still_lends_nothing_and_is_named() {
    let mut drawn = drawn(|at, bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        (at % 4 == 1).then(|| made_day(day, bell, (1.0, 0.0, 0.1)))
    });
    let whole = drawn.world.behind(drawn.today.day, REMEMBERS);
    let day = &mut drawn.world.days[41];
    let level = day.logs[300];
    day.logs[300..316].fill(level);
    let behind = drawn.world.behind(drawn.today.day, REMEMBERS);
    assert_eq!(behind.left_out, [(dates()[41], "index_stood_still")]);
    assert_eq!(behind.alike().len() + 1, whole.alike().len());
}

#[test]
fn a_past_day_lends_only_up_to_the_last_minute_its_own_index_traded() {
    let mut drawn = drawn(|at, bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        (at % 4 == 1).then(|| made_day(day, bell, (1.0, 0.0, 0.1)))
    });
    let whole = drawn.paths(300, REMEMBERS);
    let day = &mut drawn.world.days[41];
    let level = day.logs[360];
    day.logs[360..375].fill(level);
    day.logs[375] = level + 0.01;
    let of_that_day = drawn
        .world
        .sessions
        .clone()
        .into_iter()
        .map(|row| SessionRow {
            close: time!(15:15),
            on_date: Some(dates()[41]),
            ..row
        });
    drawn.world.sessions.extend(of_that_day);
    let behind = drawn.world.behind(drawn.today.day, REMEMBERS);
    assert_eq!(behind.left_out, []);
    let days = |paths: &Paths| [0, 1].map(|run| paths.runs[run].days);
    let [until, after] = days(&whole);
    assert_eq!(days(&drawn.paths(300, REMEMBERS)), [until, after - 1]);
}

#[test]
fn a_run_with_too_few_past_days_is_not_drawn_and_says_how_many_it_has() {
    let mut drawn = drawn(|at, bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        (at % 4 == 1).then(|| made_day(day, bell, (1.0, 0.0, 0.1)))
    });
    let known = drawn.world.known(&drawn.today, 60);
    let least = |drawn: &Drawn, least_past_days: usize| {
        let behind = drawn.world.behind(drawn.today.day, REMEMBERS);
        let dice = Dice {
            least_past_days,
            ..DICE
        };
        paths(&known, &behind, &RULE, dice).map(|paths| paths.count)
    };
    let days = drawn.world.behind(drawn.today.day, REMEMBERS).alike().len();
    assert_eq!(least(&drawn, days), Ok(DICE.paths));
    assert_eq!(least(&drawn, days + 1), Err(NotKnown::FewPastDays(days)));
    drawn.world.days[41].untold = vec![370];
    assert_eq!(least(&drawn, days), Err(NotKnown::FewPastDays(days - 1)));
}

#[test]
fn what_stands_behind_another_day_draws_nothing() {
    let drawn = drawn(|_, _| None);
    let known = drawn.world.known(&drawn.today, 60);
    let other = left(dates()[139], dates()[140], 1);
    let behind = drawn.world.behind(other, REMEMBERS);
    let found = paths(&known, &behind, &RULE, DICE);
    assert_eq!(found.unwrap_err(), NotKnown::AnotherDay);
}

#[test]
fn with_one_past_day_every_path_is_that_day_scaled() {
    let drawn = one_day_lent(0.1);
    let then = steps(&drawn.world.days[60].logs);
    for form in [
        REMEMBERS,
        Form {
            run: 60,
            remembers: false,
        },
    ] {
        let paths = drawn.paths(45, form);
        assert_eq!((paths.from, paths.minutes()), (45, 331));
        let start = drawn.today.logs[45].exp();
        for minute in 0..paths.minutes() {
            let spot = paths.spot(minute);
            assert!(
                spot.iter()
                    .all(|spot| *spot == spot_of(spot, paths.spot(minute)))
            );
        }
        assert!((f64::from(paths.spot(0)[7]) - start).abs() < 0.01);
        let logs: Vec<f64> = (0..331)
            .map(|at| f64::from(paths.spot(at)[0]).ln())
            .collect();
        let mut sizes = Vec::new();
        for run in paths.runs.iter().map(|held| held.run) {
            let square = |steps: &[f64]| steps.iter().map(|step| step * step).sum::<f64>();
            let ours = steps(&logs[run.from - 45..=run.to - 45]);
            let theirs = &then[run.from..run.to];
            let size = (square(&ours) / square(theirs)).sqrt();
            let alike = ours.iter().zip(theirs);
            assert!(
                alike
                    .clone()
                    .all(|(ours, theirs)| (ours - size * theirs).abs() < 1e-6)
            );
            sizes.push(size);
        }
        let apart = sizes.iter().any(|size| (size - sizes[0]).abs() > 1e-3);
        assert_eq!(apart, form.remembers, "{sizes:?}");
        assert!(
            sizes.iter().all(|size| (0.3..1.2).contains(size)),
            "{sizes:?}"
        );
    }
}

fn spot_of(_: &f32, spot: &[f32]) -> f32 {
    spot[0]
}

#[test]
fn a_past_day_read_with_the_day_s_own_numbers_gives_itself_back_index_and_volatility() {
    let mut drawn = one_day_lent(0.25);
    drawn.world.days[60].climbs = 0.5;
    let lent = drawn.world.days[60].clone();
    drawn.today = MadeDay {
        day: drawn.today.day,
        ..lent.clone()
    };
    for at in [16, 45, 47, 200, 361] {
        let paths = drawn.paths(at, REMEMBERS);
        for minute in 0..paths.minutes() {
            let (spot, height) = (paths.spot(minute)[3], paths.height(minute)[3]);
            let real = lent.logs[at + minute].exp();
            assert!(
                (f64::from(spot) - real).abs() < 0.2,
                "{at} {minute}: {spot} {real}"
            );
            if (at + minute).is_multiple_of(5) {
                let share = f64::from(height) / lent.heights[at + minute];
                assert!((share - 1.0).abs() < 0.004, "{at} {minute}: {share}");
            }
        }
    }
}

#[test]
fn a_fall_brings_its_own_rise_of_volatility_and_not_another_day_s() {
    let two = |at: usize, bell: &mut Bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        let (drift, swing) = match at % 40 {
            10 => (-0.4, 0.3),
            30 => (0.4, -0.3),
            _ => return None,
        };
        Some(made_day(day, bell, (0.8, drift, swing)))
    };
    let drawn = drawn(two);
    let paths = drawn.paths(121, REMEMBERS);
    let first = &paths.runs[0];
    assert_eq!((first.run.from, first.run.to, first.days), (121, 240, 6));
    let end = 240 - 121;
    let (mut fell, mut rose) = (0, 0);
    for path in 0..DICE.paths {
        let falls = first.taken[path] % 2 == 0;
        let went = paths.spot(end)[path] / paths.spot(0)[path];
        assert_eq!(went < 1.0, falls, "{path}");
        let own = |swing: f64| height_at(240, swing) / height_at(121, swing);
        let ruled = paths.height(end)[path] / paths.height(0)[path];
        let share = f64::from(ruled) / own(if falls { 0.3 } else { -0.3 });
        assert!((0.8..1.25).contains(&share), "{path} {falls}: {share}");
        fell += usize::from(falls);
        rose += usize::from(!falls);
    }
    assert!(fell > 60 && rose > 60, "{fell} {rose}");
}

#[test]
fn where_two_runs_meet_nothing_jumps() {
    let many = |at: usize, bell: &mut Bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        let swing = 0.3 * bell.drawn();
        at.is_multiple_of(3)
            .then(|| made_day(day, bell, (1.0, 0.0, swing)))
    };
    let paths = drawn(many).paths(
        30,
        Form {
            run: 60,
            remembers: true,
        },
    );
    let ends: Vec<usize> = paths.runs.iter().map(|held| held.run.to - 30).collect();
    assert_eq!(ends, [30, 90, 150, 210, 270, 330, 345]);
    let largest = |of: &dyn Fn(usize) -> f64, at: &dyn Fn(usize) -> bool| {
        (1..300)
            .filter(|minute| at(*minute))
            .map(of)
            .fold(0.0, f64::max)
    };
    let step = |of: fn(&Paths, usize) -> &[f32]| {
        let paths = &paths;
        move |minute: usize| {
            let two = of(paths, minute).iter().zip(of(paths, minute - 1));
            two.map(|(now, then)| f64::from((now / then).ln().abs()))
                .fold(0.0, f64::max)
        }
    };
    for of in [
        Paths::spot as fn(&Paths, usize) -> &[f32],
        Paths::height,
        Paths::grown,
    ] {
        let step = step(of);
        let meets = largest(&step, &|minute| ends.contains(&(minute - 1)));
        let inside = largest(&step, &|minute| !ends.contains(&(minute - 1)));
        assert!(meets <= inside, "{meets} {inside}");
    }
}

#[test]
fn a_path_ends_where_trading_halts_and_has_no_price_after_it() {
    let mut drawn = one_day_lent(0.0);
    let lent = &mut drawn.world.days[60].logs;
    for at in 100..376 {
        lent[at] = lent[99] - 0.004 * (at - 99) as f64;
    }
    let behind = drawn.world.behind(drawn.today.day, REMEMBERS);
    let known = drawn.world.known(&drawn.today, 60);
    let paths = paths(&known, &behind, &RULE, DICE).unwrap();
    assert_eq!(paths.halted, DICE.paths);
    let levels = paths.spots().path(7);
    let ends = levels.iter().position(|level| level.is_nan()).unwrap();
    assert_eq!(paths.first_halt(), Some(ends - 1));
    assert!(levels[ends..].iter().all(|level| level.is_nan()));
    assert!(levels[ends - 1] <= 22_500.0 && levels[ends - 2] > 22_500.0);
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let put = pricer.contract(Contract {
        side: Side::Put,
        strike: 24_000.0,
    });
    let prices = put.columns().path(7);
    assert!(prices[ends - 1] > 1_400.0 && prices[ends..].iter().all(|price| price.is_nan()));
    assert_eq!(put.unpriced, 0);
}

#[test]
fn a_minute_later_nearly_every_path_follows_the_same_days() {
    let many = |at: usize, bell: &mut Bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        at.is_multiple_of(2).then(|| MadeDay {
            vix: VIX * (0.3 * bell.drawn()).exp(),
            ..made_day(day, bell, (1.0, 0.0, 0.1))
        })
    };
    let drawn = drawn(many);
    for (at, gone) in [(60, 0), (119, 1), (120, 0), (239, 1)] {
        let (now, later) = (drawn.paths(at, REMEMBERS), drawn.paths(at + 1, REMEMBERS));
        assert_eq!(now.runs.len(), later.runs.len() + gone);
        for (now, later) in now.runs[gone..].iter().zip(&later.runs) {
            let same = now.taken.iter().zip(&later.taken).filter(|(a, b)| a == b);
            assert!(same.count() >= 190, "{at}: {:?}", now.run);
            let days: std::collections::BTreeSet<&u32> = now.taken.iter().collect();
            assert!(days.len() > 10, "{}", days.len());
        }
    }
}

#[test]
fn days_that_come_after_change_no_path() {
    let some = |at: usize, bell: &mut Bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        at.is_multiple_of(4)
            .then(|| made_day(day, bell, (1.0, 0.0, 0.1)))
    };
    let mut drawn = drawn(some);
    let before = drawn.paths(100, REMEMBERS);
    let dates = dates();
    let mut bell = Bell::new(99);
    drawn.world.days.push(MadeDay {
        day: drawn.today.day,
        ..made_day(drawn.today.day, &mut bell, (4.0, 1.0, 0.5))
    });
    let next = left(dates[141], dates[142], 1);
    drawn
        .world
        .days
        .push(made_day(next, &mut bell, (4.0, 1.0, 0.5)));
    assert_eq!(drawn.paths(100, REMEMBERS), before);
    drawn.world.days[8] = made_day(drawn.world.days[8].day, &mut bell, (4.0, 1.0, 0.5));
    assert_ne!(drawn.paths(100, REMEMBERS), before);
}

#[test]
fn a_form_that_asks_the_size_once_asks_it_for_the_rest_of_the_day() {
    let drawn = one_day_lent(0.0);
    let logs = &drawn.today.logs[..=60];
    let size = |run: usize, remembers: bool| {
        let behind = drawn.world.behind(drawn.today.day, Form { run, remembers });
        behind.size(logs, 60, 0.14)
    };
    let whole = size(375, true);
    assert_eq!([size(60, false), size(120, false)], [whole; 2]);
    let [short, long] = [60, 120].map(|run| size(run, true));
    assert!(short != whole && long != whole && short != long);
}
