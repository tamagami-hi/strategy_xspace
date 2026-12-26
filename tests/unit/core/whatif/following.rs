use super::*;
use crate::whatif::form::{Dial, Shape};
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::rules::Alone;
use time::macros::date;

struct Made {
    fall: f64,
    rise: f64,
    drift: f64,
}

impl Dialled for Made {
    fn shape(&self) -> Shape {
        Shape::Height
    }

    fn alone(&self, _: Key) -> Option<Alone> {
        Some(Alone {
            drift: self.drift,
            ..Alone::NOTHING
        })
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        let dial = match key.way {
            Way::Fall => self.fall,
            Way::Rise => self.rise,
        };
        Some(Dial::One { dial })
    }
}

const TRUE: Made = Made {
    fall: 1.4,
    rise: 0.8,
    drift: 0.0,
};
const EVERY: u64 = 1_800;

fn judged(at: usize) -> Judged {
    let truth = Truth::Height {
        fall: TRUE.fall,
        rise: TRUE.rise,
    };
    let held = Held::of(Market {
        noise: 0.0,
        ..Market::of(truth, weekdays(date!(2019 - 03 - 04), 8))
    });
    let day = held.market.days()[at];
    Judged::read(day, &held.market.frames(&day), &held.known()).unwrap()
}

#[test]
fn a_day_tells_what_the_rule_s_numbers_lack() {
    let off = Made {
        fall: TRUE.fall + 0.05,
        rise: TRUE.rise - 0.05,
        drift: 0.1,
    };
    let lacks: Step = [-0.1, -0.05, 0.05];
    let mut ways = [0, 0];
    for at in 0..6 {
        let judged = judged(at);
        let [right, told] =
            <[DayMisses; 2]>::try_from(misses_of(&judged, EVERY, &[&TRUE, &off])).unwrap();
        assert_eq!((told.date, told.days_left), (judged.day.date, 1 - at % 2));
        assert!(!told.misses.is_empty(), "{:?}", told.unread);
        assert_eq!(right.misses.len(), told.misses.len());
        for (right, told) in right.misses.iter().zip(&told.misses) {
            let way = usize::from(told.by[1] == 0.0);
            assert_eq!(told.by[2 - way], 0.0);
            assert!(told.by[1 + way].abs() > 1e-4 && told.by[0] > 0.0);
            ways[way] += 1;
            let left = told.left(&lacks) - right.missed;
            assert!(left.abs() < 2e-5, "{left} of {}", told.missed);
            let more = told.missed - right.missed;
            assert!(more < 0.0 && more.abs() > 100.0 * left.abs(), "{more}");
        }
        assert_eq!(told, misses_of(&judged, EVERY, &[&off]).remove(0));
    }
    assert!(ways[0] > 5 && ways[1] > 5, "{ways:?}");
}

#[test]
fn no_pair_ends_where_the_settlement_is_averaged() {
    let (eve, expiry) = (judged(0), judged(1));
    let pairs = |day: &Judged| {
        let told = misses_of(day, EVERY, &[&TRUE]).remove(0);
        assert_eq!(told.unread, Missed::new(), "not even asked");
        told.misses.len()
    };
    assert_eq!((pairs(&eve), pairs(&expiry)), (11, 10));
}

fn day(date: Date, days_left: usize, by: &[Step], numbers: Step) -> DayMisses {
    let missed = |by: &Step| by.iter().zip(numbers).map(|(by, number)| by * number).sum();
    let misses = by.iter().map(|by| Miss {
        by: *by,
        missed: missed(by),
    });
    DayMisses {
        date,
        days_left,
        misses: misses.collect(),
        unread: Missed::new(),
    }
}

const BY: [Step; 4] = [
    [0.1, 0.2, 0.0],
    [0.2, 0.1, 0.0],
    [0.1, 0.0, 0.3],
    [0.2, 0.0, 0.1],
];
const LEARNT: Step = [0.5, 0.2, -0.3];

fn dates() -> Vec<Date> {
    weekdays(date!(2021 - 01 - 01), 1_000)
}

fn history(numbers: impl Fn(usize) -> Step) -> Vec<DayMisses> {
    let dates = dates().into_iter().enumerate();
    dates
        .map(|(at, date)| day(date, 4 - at % 5, &BY, numbers(at)))
        .collect()
}

fn on_and_off(at: usize) -> Step {
    match (at / 80).is_multiple_of(2) {
        true => LEARNT,
        false => Step::default(),
    }
}

fn follow(year: i32, days: &[DayMisses]) -> YearFollowed {
    followed(year, &days.iter().collect::<Vec<_>>(), &dates())
}

fn near(found: Step, told: Step, by: f64) {
    for (found, told) in found.into_iter().zip(told) {
        assert!((found - told).abs() < by, "{found} for {told}");
    }
}

#[test]
fn the_first_step_is_the_least_squares_with_its_pull_by_hand() {
    let days = [day(date!(2021 - 01 - 01), 0, &[[0.2, 0.1, 0.0]], LEARNT)];
    let placed: Vec<(usize, &DayMisses)> = vec![(0, &days[0]), (5, &days[0]), (10, &days[0])];
    let kinds = [Kind {
        trading_days_apart: 5.0,
        sizes: [0.2, 0.1, 1.0],
    }; KINDS];
    let follows = Follows {
        halved_after: 2.0,
        pull: 1.0,
    };
    let found = walk(&placed, &kinds, follows);
    assert_eq!(found[0], Step::default());
    let missed = 0.2 * 0.5 + 0.1 * 0.2;
    let once = |weight: f64| weight * missed / (1.0 + 2.0 * weight);
    let half = 0.5_f64.sqrt();
    near(found[1], [once(half) / 0.2, once(half) / 0.1, 0.0], 1e-12);
    let twice = half * half + half;
    near(found[2], [once(twice) / 0.2, once(twice) / 0.1, 0.0], 1e-12);
}

#[test]
fn numbers_that_change_are_followed_and_the_year_s_follow_soon() {
    let turns = |at: usize| match (at / 60) % 2 {
        0 => LEARNT,
        _ => LEARNT.map(|number| -number),
    };
    let days = history(turns);
    let found = follow(2024, &days);
    let follows = found.follows.unwrap();
    assert!(
        follows.halved_after <= 5.0 && follows.pull <= 0.3,
        "{follows:?}"
    );
    assert!(found.missed_with.unwrap() < 0.5 * found.missed_without.unwrap());
    assert_eq!(
        found.days_before,
        days.iter().filter(|day| day.date.year() < 2024).count()
    );
    let in_year = days.iter().enumerate();
    let in_year = in_year.filter(|(_, day)| day.date.year() == 2024);
    assert_eq!(found.steps.len(), in_year.clone().count());
    let late = in_year.filter(|(at, day)| at % 60 >= 55 && day.days_left > 1);
    for (at, day) in late {
        let (kind, step) = found.steps[&day.date];
        assert_eq!(kind, 2);
        near(step, turns(at), 0.12);
    }
}

#[test]
fn numbers_that_stand_still_take_no_step() {
    let luck = |at: usize| match at.is_multiple_of(2) {
        true => LEARNT,
        false => LEARNT.map(|number| -number),
    };
    let mut days = history(|_| Step::default());
    for (at, day) in days.iter_mut().enumerate() {
        let numbers = luck(at / 5);
        *day = super::tests::day(day.date, day.days_left, &BY, numbers);
    }
    let found = follow(2024, &days);
    assert_eq!(
        (found.follows, found.missed_with),
        (None, found.missed_without)
    );
    assert!(
        found
            .steps
            .values()
            .all(|(_, step)| *step == Step::default())
    );
    let none = follow(2021, &days);
    assert_eq!(
        (none.days_before, none.follows, none.missed_without),
        (0, None, None)
    );
    assert_eq!(none.steps.len(), 261);
}

#[test]
fn a_step_is_learnt_from_the_days_before_alone_and_its_pace_from_the_years_before() {
    let days = history(on_and_off);
    let found = follow(2024, &days);
    let from = days.iter().position(|day| day.date.year() == 2024).unwrap() + 40;
    let mut altered = days.clone();
    for day in &mut altered[from..] {
        *day = super::tests::day(day.date, day.days_left, &BY, [9.0, -9.0, 9.0]);
    }
    let other = follow(2024, &altered);
    assert_eq!(
        (found.follows, found.missed_with),
        (other.follows, other.missed_with)
    );
    let first_altered = |kind: usize| (from..).find(|at| days[*at].kind() == kind).unwrap();
    let in_year = days.iter().enumerate();
    for (at, day) in in_year.filter(|(_, day)| day.date.year() == 2024) {
        let same = found.steps[&day.date] == other.steps[&day.date];
        assert_eq!(same, at <= first_altered(day.kind()), "{at}");
    }
}

#[test]
fn a_day_counts_once_and_one_that_was_not_read_counts_for_nothing() {
    let days = history(on_and_off);
    let found = follow(2024, &days);
    let mut thrice = days.clone();
    for day in thrice.iter_mut().step_by(7) {
        day.misses = [&day.misses[..]; 3].concat();
    }
    let other = follow(2024, &thrice);
    assert_eq!(found.follows, other.follows);
    for (date, (_, step)) in &found.steps {
        near(other.steps[date].1, *step, 1e-9);
    }
    let at = days.iter().position(|day| day.date.year() == 2024).unwrap() + 30;
    let mut unread = days.clone();
    unread[at].misses.clear();
    unread[at].unread.insert("no_frame".to_string(), 3);
    let mut without = days.clone();
    without.remove(at);
    let (unread, without) = (follow(2024, &unread), follow(2024, &without));
    assert_eq!(unread.steps[&days[at].date], found.steps[&days[at].date]);
    assert_eq!(unread.starts_not_read["no_frame"], 3);
    let mut steps = unread.steps.clone();
    steps.remove(&days[at].date);
    assert_eq!(steps.len(), without.steps.len());
    for (date, (_, step)) in steps {
        near(without.steps[&date].1, step, 1e-12);
    }
}

#[test]
fn what_was_learnt_fades_over_the_days_that_were_not_read() {
    let turns = |at: usize| on_and_off(at + 40);
    let days = history(turns);
    let first = days.iter().position(|day| day.date.year() == 2024).unwrap();
    let mut gap = days.clone();
    gap.drain(first..first + 100);
    let next = gap.iter().find(|day| day.date.year() == 2024).unwrap();
    let hidden: Vec<Date> = days[first..first + 100]
        .iter()
        .map(|day| day.date)
        .collect();
    let told = follow(2024, &gap).steps[&next.date].1;
    let known: Vec<Date> = dates()
        .into_iter()
        .filter(|date| !hidden.contains(date))
        .collect();
    let as_if_none = followed(2024, &gap.iter().collect::<Vec<_>>(), &known);
    let as_if_none = as_if_none.steps[&next.date].1;
    assert!(as_if_none[0].abs() > 0.1, "{as_if_none:?}");
    assert!(
        told[0].abs() < 0.5 * as_if_none[0].abs(),
        "{told:?} {as_if_none:?}"
    );
}
