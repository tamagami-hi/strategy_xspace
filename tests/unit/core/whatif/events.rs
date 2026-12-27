use super::*;
use crate::whatif::behind::tests::{MadeDay, REMEMBERS, RULE, World, left, made_day, others};
use crate::whatif::made::weekdays;
use crate::whatif::paths::{Dice, paths};
use crate::whatif::walk::tests::{Bell, OPENS};
use time::macros::date;

const TEN: usize = 45;
const FAR: f64 = 0.08;

pub(super) struct Scene {
    pub world: World,
    pub today: MadeDay,
    pub table: PastTable,
    pub behind: Behind,
    pub dates: Vec<Date>,
}

pub(super) fn scene(
    days_left: usize,
    on: usize,
    change: impl Fn(&mut [MadeDay], &mut MadeDay),
) -> Scene {
    let dates = weekdays(date!(2022 - 01 - 03), on.max(140) + 10);
    let mut bell = Bell::new(21);
    let mut days = others(&dates[..on - 7], &mut bell);
    let of = |at: usize| left(dates[at], dates[at + days_left], days_left);
    for at in (0..days.len()).step_by(4) {
        days[at] = made_day(of(at), &mut bell, (1.2, 0.0, 0.1));
    }
    let mut today = made_day(of(on), &mut bell, (0.3, 0.0, 0.0));
    change(&mut days, &mut today);
    let world = World::of(&dates, days);
    Scene {
        table: world.table(),
        behind: world.behind(today.day, REMEMBERS),
        world,
        today,
        dates,
    }
}

pub(super) fn as_made(_: &mut [MadeDay], _: &mut MadeDay) {}

impl Scene {
    pub fn drawn(&self, at: usize) -> (Known, Paths) {
        let known = self.world.known(&self.today, at);
        let dice = Dice {
            seed: 8,
            paths: 53,
            least_past_days: 1,
        };
        let paths = paths(&known, &self.behind, &RULE, dice).unwrap();
        (known, paths)
    }

    pub fn told(&self, (known, paths): &(Known, Paths), entered: &[Entered]) -> Vec<Explained> {
        let earlier = Earlier {
            index: Index::Nifty,
            table: &self.table,
            trading: &self.world.trading,
            sessions: &self.world.sessions,
            entered,
        };
        explained(known, earlier, (paths, &self.behind))
    }

    pub fn one(&self, at: usize, entered: &[Entered], kind: Kind) -> Explained {
        let told = self.told(&self.drawn(at), entered);
        let mut found = told.into_iter().filter(|explained| explained.kind == kind);
        found.next().unwrap()
    }

    fn event(&self, at: usize, kind: &str, words: &str) -> Entered {
        Entered::of(self.dates[at], kind, words).unwrap()
    }

    pub fn ts(&self, at: usize) -> u64 {
        stamp(self.today.day.date, OPENS + at as u16)
    }

    fn went(&self, day: usize, from: usize, to: usize) -> f64 {
        let logs = &self.world.days[day].logs;
        let away = logs[from..=to].iter();
        let away = away.map(|log| 100.0 * ((log - logs[from]).exp() - 1.0).abs());
        away.fold(0.0, f64::max)
    }
}

fn middle_path(paths: &Paths, from: usize, to: usize) -> f64 {
    let furthest = (0..paths.count).map(|path| {
        let levels = paths.spots().path(path);
        let away = levels[from..=to].iter();
        let away = away.map(|level| 100.0 * f64::from(level / levels[from] - 1.0).abs());
        away.fold(0.0, f64::max)
    });
    let mut furthest: Vec<f64> = furthest.collect();
    furthest.sort_by(f64::total_cmp);
    furthest[paths.count / 2]
}

pub(super) fn near(found: Option<f64>, expected: f64) {
    let found = found.unwrap_or(f64::NAN);
    assert!((found - expected).abs() < 0.002, "{found} for {expected}");
}

fn decisions(scene: &Scene) -> Vec<Entered> {
    let of = |at: usize| scene.event(at, "policy", "a decision, 10:00");
    [10, 30, 50, 70, 140].map(of).to_vec()
}

#[test]
fn a_decision_ahead_is_told_with_its_hour_its_days_and_how_far_they_went() {
    let scene = scene(1, 140, as_made);
    let entered = decisions(&scene);
    let drawn = scene.drawn(30);
    let told = scene.told(&drawn, &entered);
    let told = told.iter().find(|told| told.kind == Kind::Policy).unwrap();
    assert_eq!(told.at_ts, Some(scene.ts(TEN)));
    let all = EarlierDays {
        days: 4,
        not_read: 0,
        without_a_minute: 0,
    };
    assert_eq!((told.earlier, told.missing.len()), (all, 0));
    let [quarter, hour] = &told.stretches[..] else {
        panic!("{:?}", told.stretches);
    };
    assert_eq!((quarter.by, hour.by), (By::QuarterHour, By::Hour));
    for (place, stretch, to) in [(0, quarter, TEN + 15), (1, hour, TEN + 60)] {
        assert_eq!(stretch.from_ts, scene.ts(TEN));
        assert_eq!(stretch.to_ts, scene.ts(to));
        let path = middle_path(&drawn.1, TEN - 30, to - 30);
        near(stretch.drawn_percent, path);
        let mut times = [10, 30, 50, 70].map(|day| scene.went(day, TEN, to) / path);
        for (day, times) in told.days.iter().rev().zip(times) {
            near(day.went[place].unwrap().times, times);
        }
        assert_eq!(stretch.days, 4);
        let further = times.iter().filter(|times| **times > 1.0).count();
        assert_eq!(stretch.further, further);
        times.sort_by(f64::total_cmp);
        near(stretch.middle_times, (times[1] + times[2]) / 2.0);
        near(stretch.furthest_times, times[3]);
    }
    let quarter = told.quarter_hour.unwrap();
    let mut went = [10, 30, 50, 70].map(|day| scene.went(day, TEN, TEN + 15));
    went.sort_by(f64::total_cmp);
    assert_eq!(quarter.days, 4);
    near(quarter.middle_percent, (went[1] + went[2]) / 2.0);
    near(quarter.furthest_percent, went[3]);
    let named: Vec<Date> = told.days.iter().map(|day| day.day).collect();
    assert_eq!(named, [70, 50, 30, 10].map(|at| scene.dates[at]));
    let first = &told.days[0];
    assert_eq!(first.words.as_deref(), Some("a decision, 10:00"));
    assert_eq!(first.at_ts, Some(stamp(first.day, OPENS + TEN as u16)));
}

#[test]
fn a_decision_outside_the_schedule_is_told_from_its_own_minute_on() {
    let scene = scene(1, 140, as_made);
    let mut entered = decisions(&scene);
    entered.pop();
    entered.push(scene.event(140, "policy", "a decision (outside the schedule), 10:00"));
    let is_told = |at: usize| {
        let told = scene.told(&scene.drawn(at), &entered);
        told.iter().any(|told| told.kind == Kind::Policy)
    };
    assert!(!is_told(30) && !is_told(TEN - 1));
    assert!(is_told(TEN) && is_told(TEN + 20));
}

#[test]
fn once_it_has_come_each_stretch_is_what_is_left_of_it_until_none_is() {
    let scene = scene(1, 140, as_made);
    let entered = decisions(&scene);
    let at = |at: usize| scene.one(at, &entered, Kind::Policy);
    let five_past = at(TEN + 5);
    let [quarter, hour] = &five_past.stretches[..] else {
        panic!("{:?}", five_past.stretches);
    };
    assert_eq!(quarter.from_ts, scene.ts(TEN + 5));
    assert_eq!(
        (quarter.to_ts, hour.to_ts),
        (scene.ts(TEN + 15), scene.ts(TEN + 60))
    );
    let then = five_past.days[3].went[0].unwrap();
    near(Some(then.percent), scene.went(10, TEN + 5, TEN + 15));
    let later = at(TEN + 15);
    assert_eq!(later.stretches.len(), 1);
    assert_eq!(later.stretches[0].by, By::Hour);
    let over = at(TEN + 60);
    assert_eq!(over.stretches, []);
    assert_eq!(over.missing["stretches"], "no_stretch_left");
    assert_eq!(over.quarter_hour, five_past.quarter_hour);
    assert_eq!(over.earlier.days, 4);
}

#[test]
fn a_day_without_a_minute_is_counted_and_gives_no_stretch() {
    let scene = scene(1, 140, as_made);
    let mut entered = decisions(&scene);
    entered[1].words = "a decision".to_string();
    let told = scene.one(30, &entered, Kind::Policy);
    assert_eq!((told.earlier.days, told.earlier.without_a_minute), (4, 1));
    assert_eq!((told.stretches[0].days, told.stretches[1].days), (3, 3));
    assert_eq!(told.quarter_hour.unwrap().days, 3);
    assert_eq!(
        (told.days[2].at_ts, &told.days[2].went[..]),
        (None, &[None, None][..])
    );
    entered[4].words = "a decision".to_string();
    let told = scene.one(30, &entered, Kind::Policy);
    assert_eq!((told.at_ts, &told.stretches[..]), (None, &[][..]));
    assert_eq!(told.missing["at_ts"], "minute_not_entered");
    assert_eq!(told.missing["stretches"], "minute_not_entered");
    assert_eq!(told.quarter_hour.unwrap().days, 3);
}

#[test]
fn a_decision_at_another_hour_is_held_against_what_is_usual_at_that_hour() {
    let scene = scene(1, 140, as_made);
    let mut entered = decisions(&scene);
    entered[0].words = "a decision, 11:45".to_string();
    let drawn = scene.drawn(30);
    let told = scene.told(&drawn, &entered);
    let told = told.iter().find(|told| told.kind == Kind::Policy).unwrap();
    let marked = [10, 30, 50, 70];
    let ordinary = (0..scene.world.days.len()).filter(|day| !marked.contains(day));
    let usual = |from: usize| {
        let went = ordinary.clone().map(|day| scene.went(day, from, from + 15));
        middle(went.collect()).unwrap()
    };
    let then = TEN + 105;
    let raw = scene.went(10, then, then + 15) / middle_path(&drawn.1, TEN - 30, TEN - 15);
    let went = told.days[3].went[0].unwrap();
    near(Some(went.percent), scene.went(10, then, then + 15));
    near(went.times, raw * usual(TEN) / usual(then));
    assert_ne!(usual(TEN), usual(then));
}

#[test]
fn an_event_that_is_not_held_is_counted_as_not_read_and_a_later_one_not_at_all() {
    let scene = scene(1, 140, as_made);
    let mut entered = decisions(&scene);
    entered.push(scene.event(135, "policy", "a decision, 10:00"));
    entered.push(scene.event(141, "policy", "a decision, 10:00"));
    entered.push(scene.event(20, "budget", "a budget, 11:00"));
    let told = scene.one(30, &entered, Kind::Policy);
    assert_eq!((told.earlier.days, told.earlier.not_read), (4, 1));
    let kinds = scene.told(&scene.drawn(30), &entered);
    assert!(kinds.iter().all(|told| told.kind != Kind::Budget));
}

#[test]
fn two_days_have_no_middle_and_none_has_no_figure() {
    let scene = scene(1, 140, as_made);
    let entered = decisions(&scene);
    let two = scene.one(30, &entered[2..], Kind::Policy);
    assert_eq!(
        (two.stretches[0].days, two.stretches[0].middle_times),
        (2, None)
    );
    assert_eq!(two.quarter_hour.unwrap().middle_percent, None);
    assert_eq!(two.missing["middle_times"], "fewer_than_three_days");
    assert!(
        two.days
            .iter()
            .all(|day| day.went[0].unwrap().times.is_some())
    );
    let none = scene.one(30, &entered[4..], Kind::Policy);
    assert_eq!((none.earlier.days, none.days.len()), (0, 0));
    assert_eq!(none.missing["days"], "no_earlier_day");
    let first = none.stretches[0];
    assert_eq!((first.days, first.further), (0, 0));
    assert_eq!((first.middle_times, first.furthest_times), (None, None));
    let nothing = QuarterHour {
        days: 0,
        middle_percent: None,
        furthest_percent: None,
    };
    assert_eq!(none.quarter_hour, Some(nothing));
}

#[test]
fn nothing_after_the_picture_s_minute_changes_what_is_told() {
    let one = scene(1, 140, as_made);
    let other = scene(1, 140, |_, today| {
        for log in &mut today.logs[31..] {
            *log += FAR;
        }
    });
    let mut entered = decisions(&one);
    entered.push(one.event(5, "budget", "a budget, 11:00"));
    entered.push(one.event(140, "budget", "a budget, 11:00"));
    let told = one.told(&one.drawn(30), &entered);
    assert_eq!(other.told(&other.drawn(30), &entered), told);
    assert_eq!(told.len(), 3);
    entered.push(one.event(145, "budget", "a budget, 11:00"));
    assert_eq!(one.told(&one.drawn(30), &entered), told);
}

#[test]
fn a_budget_is_followed_to_the_close_and_an_election_from_the_picture_s_minute() {
    let scene = scene(1, 140, as_made);
    let of = |kind: &str, words: &str| [15, 35, 55, 140].map(|at| scene.event(at, kind, words));
    let budget = scene.one(30, &of("budget", "a budget, 11:00"), Kind::Budget);
    let by: Vec<By> = budget.stretches.iter().map(|stretch| stretch.by).collect();
    assert_eq!(by, [By::QuarterHour, By::Hour, By::Close]);
    assert_eq!(budget.stretches[2].from_ts, scene.ts(105));
    assert_eq!(budget.stretches[2].to_ts, scene.ts(375));
    let went = budget.days[2].went[2].unwrap();
    near(Some(went.percent), scene.went(15, 105, 375));
    let election = scene.one(30, &of("election", "results, 08:00"), Kind::Election);
    let [stretch] = &election.stretches[..] else {
        panic!("{:?}", election.stretches);
    };
    assert_eq!((stretch.by, stretch.days), (By::Close, 3));
    assert_eq!(
        (stretch.from_ts, stretch.to_ts),
        (scene.ts(30), scene.ts(375))
    );
    assert_eq!(election.quarter_hour, None);
    assert_eq!(election.at_ts, Some(stamp(scene.today.day.date, 480)));
}

#[test]
fn the_days_the_paths_are_drawn_from_are_counted_with_those_of_the_kind() {
    let scene = scene(1, 140, as_made);
    let entered = [12, 13, 16, 140].map(|at| scene.event(at, "policy", "a decision, 10:00"));
    let told = scene.one(30, &entered, Kind::Policy);
    let from = DrawnFrom {
        days: scene.behind.alike().len(),
        such: 2,
    };
    assert_eq!(told.drawn_from, Some(from));
}

#[test]
fn the_newest_twenty_are_named_and_the_one_that_went_furthest() {
    let scene = scene(1, 140, |days, _| {
        for log in &mut days[3].logs[TEN + 1..] {
            *log += FAR;
        }
    });
    let mut entered: Vec<Entered> = (0..30)
        .map(|at| scene.event(at, "policy", "a decision, 10:00"))
        .collect();
    entered.push(scene.event(140, "policy", "a decision, 10:00"));
    let told = scene.one(30, &entered, Kind::Policy);
    assert_eq!((told.earlier.days, told.days.len()), (30, NAMED + 1));
    assert_eq!(told.days[NAMED - 1].day, scene.dates[10]);
    assert_eq!(told.days[NAMED].day, scene.dates[3]);
}
