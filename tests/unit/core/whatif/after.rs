use super::*;
use crate::whatif::form::{After, Dial, Key, Shape};
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::rules::Alone;
use time::macros::date;

pub(crate) struct ByWay {
    pub(crate) fall: f64,
    pub(crate) rise: f64,
}

pub(crate) const TRUE: ByWay = ByWay {
    fall: 1.4,
    rise: 0.8,
};

impl Dialled for ByWay {
    fn shape(&self) -> Shape {
        Shape::Height
    }

    fn alone(&self, _: Key) -> Option<Alone> {
        Some(Alone::NOTHING)
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        let dial = match key.way {
            Way::Fall => self.fall,
            Way::Rise => self.rise,
        };
        (key.after != After::Close).then_some(Dial::One { dial })
    }
}

pub(crate) fn market(back: f64, cools: f64, days: usize) -> Held {
    let truth = Truth::Height {
        fall: TRUE.fall,
        rise: TRUE.rise,
    };
    Held::of(Market {
        back,
        cools,
        noise: 0.0005,
        strikes_a_side: 20,
        list_moves: 0,
        ..Market::of(truth, weekdays(date!(2023 - 03 - 01), days))
    })
}

fn judged(held: &Held, at: usize) -> Judged {
    let day = held.market.days()[at];
    Judged::read(day, &held.market.frames(&day), &held.known()).unwrap()
}

pub(crate) fn after_days(held: &Held) -> Vec<AfterDay> {
    let days = 0..held.market.days().len();
    days.map(|at| after_day(&judged(held, at), &TRUE)).collect()
}

fn minute_of(day: &Judged, second: u64) -> u64 {
    (second - day.hours.open) / MINUTE
}

fn off(later: &Later, options: Options) -> f64 {
    let sums = &later.options[&options];
    (sums.predicted[0] - sums.real) / sums.real
}

#[test]
fn a_fast_fall_is_read_from_its_furthest_point_and_from_the_minute_it_was_fast() {
    let held = market(1.0, 0.0, 4);
    let day = judged(&held, 0);
    let found = after_day(&day, &TRUE);
    let ways: Vec<Way> = found.moves.iter().map(|held| held.way).collect();
    assert_eq!(ways, Way::ALL, "the way back is as fast");
    assert!(found.too_late.is_empty());
    let fell = &found.moves[0];
    assert_eq!(fell.way, Way::Fall);
    let move_ = [fell.found.began, fell.found.first_fast, fell.found.furthest];
    assert_eq!(move_.map(|second| minute_of(&day, second)), [83, 143, 200]);
    assert!((fell.movement + 0.0102 + 0.000_005 * 117.0).abs() < 1e-6);
    let places: Vec<(Since, u64)> = fell
        .later
        .iter()
        .map(|later| (later.since, later.minutes))
        .collect();
    let expected = Since::ALL.map(|since| LATER.map(|minutes| (since, minutes)));
    assert_eq!(places, expected.concat());
    let gained = fell.gained.unwrap();
    let [then, now] = [fell.found.began, fell.found.furthest].map(|at| day.cut(at).unwrap());
    assert!((gained - (now.height / then.height).ln()).abs() < 1e-12);
    assert!(gained > 0.02, "a fall lifts volatility: {gained}");
    let usual_days = fell.usual_days.unwrap();
    assert!((usual_days - fell.movement.abs() / then.height).abs() < 0.02);
    for later in fell.later.iter().filter(|later| later.minutes < 120) {
        assert!(later.left_over.unwrap().abs() < 0.01, "{later:?}");
        for options in Options::ALL {
            let limit = if options.are_near() { 0.03 } else { 0.05 };
            assert!(off(later, options).abs() < limit, "{options:?} {later:?}");
        }
    }
}

#[test]
fn what_cools_after_the_furthest_point_is_left_over_minute_by_minute() {
    let held = market(1.0, 0.10, 4);
    let found = after_day(&judged(&held, 0), &TRUE);
    let fell = &found.moves[0];
    let since = |since, minutes| {
        let mut held = fell.later.iter();
        let found = held.find(|later| (later.since, later.minutes) == (since, minutes));
        found.unwrap()
    };
    for (minutes, cooled) in [(30, -0.05), (60, -0.10), (120, -0.20)] {
        let left = since(Since::Furthest, minutes).left_over.unwrap();
        assert!((left - cooled).abs() < 0.01, "{minutes}: {left}");
        let far = off(since(Since::Furthest, minutes), Options::FarPuts);
        assert!(far > -cooled, "too dear: {far}");
    }
    let early = since(Since::FirstFast, 30).left_over.unwrap();
    assert!(early.abs() < 0.01, "it cools later: {early}");
}

#[test]
fn a_day_that_comes_back_to_its_furthest_point_names_the_minutes_and_the_rest() {
    let turned = judged(&market(1.0, 0.0, 4), 0);
    let found = after_day(&turned, &TRUE);
    let [fell, rose] = &found.moves[..] else {
        panic!("a fall and the way back: {found:?}");
    };
    assert_eq!(fell.back, None, "it stands a percent away");
    assert_eq!(minute_of(&turned, rose.found.furthest), 260);
    assert_eq!(rose.back.unwrap().minutes, 15, "it hardly moves again");
    let straight = judged(&market(0.0, 0.10, 4), 0);
    let found = after_day(&straight, &TRUE);
    assert_eq!(found.moves.len(), 1);
    let stands = found.moves[0].back.unwrap();
    assert_eq!(minute_of(&straight, found.moves[0].found.furthest), 345);
    assert_eq!(stands.minutes, 15);
    assert!(
        (stands.left_over.unwrap() + 0.025).abs() < 0.01,
        "{stands:?}"
    );
}

#[test]
fn a_move_that_is_fast_too_late_is_counted_and_one_without_a_dial_is_missed() {
    let held = market(0.0, 0.0, 4);
    let mut late = judged(&held, 0);
    let open = late.hours.open;
    let closes = (1..=375).map(|minute| {
        let level = if minute < 350 { 25_000.0 } else { 24_700.0 };
        (open + minute * MINUTE, level)
    });
    late.minutes = crate::whatif::spot::Minutes::of_closes(closes);
    let found = after_day(&late, &TRUE);
    assert_eq!((found.moves.len(), &found.too_late), (0, &vec![Way::Fall]));
    struct Nothing;
    impl Dialled for Nothing {
        fn shape(&self) -> Shape {
            Shape::Height
        }

        fn alone(&self, _: Key) -> Option<Alone> {
            None
        }

        fn dial(&self, _: Key) -> Option<Dial> {
            None
        }
    }
    let without = after_day(&judged(&held, 0), &Nothing);
    assert!(without.moves[0].later.is_empty());
    let missed = |since: Since| without.missed[&format!("{}_{NO_DIAL}", since.name())];
    assert_eq!(missed(Since::FirstFast), 3);
    assert_eq!(missed(Since::Furthest), 1, "the day leaves half an hour");
    assert_eq!(without.missed["furthest_point_the_day_ends_before"], 2);
}

#[test]
fn an_option_is_near_on_both_sides_and_far_only_out_of_the_money() {
    let of = |side, away| Options::of(side, away);
    for (side, sign) in [(Side::Call, 1.0), (Side::Put, -1.0)] {
        let [near, far] = match side {
            Side::Call => [Options::NearCalls, Options::FarCalls],
            Side::Put => [Options::NearPuts, Options::FarPuts],
        };
        for away in [-0.01, -0.004, 0.0, 0.01] {
            assert_eq!(of(side, sign * away), Some(near));
        }
        assert_eq!(of(side, sign * 0.0101), Some(far));
        assert_eq!(of(side, sign * 0.03), Some(far));
        assert_eq!(of(side, sign * 0.0301), None);
        assert_eq!(of(side, sign * -0.0101), None, "in the money");
    }
    let follow = |way| Options::ALL.map(|options| options.follow(way));
    assert_eq!(follow(Way::Fall), [true, false, true, false]);
    assert_eq!(follow(Way::Rise), [false, true, false, true]);
}
