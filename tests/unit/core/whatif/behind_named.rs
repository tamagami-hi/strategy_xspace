use super::tests::{MadeDay, REMEMBERS, RULE, VIX, World, height_at, left, made_day, with_one};
use super::*;
use crate::whatif::clock::{LeastDays, Past};
use crate::whatif::judging::{BY_ITS_OWN_CLOCK, LIKE_AN_HOUR, WHOLE};
use crate::whatif::like::tests::a_market_that_wakes;
use crate::whatif::made::weekdays;
use crate::whatif::past_day::{NightKind, PastDay};
use crate::whatif::paths::paths;
use crate::whatif::paths::tests::DICE;
use crate::whatif::walk::tests::Bell;
use time::macros::date;

const SLOTS: f64 = 75.0;
const SLOTS_TO_A_QUARTER_PAST_THREE: f64 = 72.0;

pub(crate) fn a_clock_that_changes(on: Date) -> Past {
    a_clock_from(date!(2021 - 12 - 01), on)
}

pub(crate) fn a_clock_from(first: Date, on: Date) -> Past {
    let days = weekdays(first, 160).into_iter();
    let made = days.map(|date| {
        let morning = if date < on { 0.001 } else { 0.002 };
        let slots = (0..75).map(|slot| Some(if slot < 25 { morning } else { 0.001 }));
        let kind = match date.weekday() {
            time::Weekday::Monday => NightKind::Weekend,
            _ => NightKind::Ordinary,
        };
        PastDay {
            date,
            vix: 12.0,
            night: Some((kind, 0.004)),
            slots: slots.collect(),
            averaging_opens: Vec::new(),
            auction: None,
        }
    });
    let least = LeastDays {
        usual: 3,
        scored: 250,
        auctions: 1,
        nights: 1,
    };
    Past::new(made.collect(), least)
}

fn moves_in(slots: f64, day: f64) -> f64 {
    let (slot, night) = (0.0008_f64.powi(2), 0.0035_f64.powi(2));
    (slots * slot / (day * slot + night)).sqrt()
}

pub(crate) fn moves_of(slots: f64) -> f64 {
    moves_in(slots, SLOTS)
}

#[test]
fn a_past_day_s_options_priced_what_was_left_of_that_day_and_not_of_their_life() {
    let close = |found: Option<(f64, f64)>, height: f64, moves: f64| {
        let (priced, expected) = found.unwrap();
        let by_hand = height * moves;
        assert!((priced / by_hand - 1.0).abs() < 1e-5, "{priced} {by_hand}");
        assert!(expected > 0.0);
    };
    let of = |behind: &Behind, at: usize| {
        let [then] = behind.alike() else {
            panic!("one day is alike");
        };
        let rest = behind.rest_of_the_day(130).unwrap();
        behind.priced_and_expected(&rest, then, at)
    };
    for days_left in [0, 1] {
        let (mut world, behind) = with_one(days_left, |_| {});
        close(of(&behind, 130), height_at(130, 0.2), moves_of(49.0));
        close(of(&behind, 345), height_at(345, 0.2), moves_of(6.0));
        assert_eq!(of(&behind, 350).is_some(), days_left == 1);
        assert_eq!(of(&behind, 375), None);
        assert!((behind.between(130, 345) - moves_of(43.0).powi(2)).abs() < 1e-12);
        let date = world.days[70].day.date;
        let earlier = world.sessions.clone().into_iter();
        let earlier = earlier.map(|row| crate::tables::SessionRow {
            close: time::macros::time!(15:15),
            on_date: Some(date),
            ..row
        });
        world.sessions.extend(earlier);
        let behind = world.behind(behind.day(), REMEMBERS);
        let by_three_fifteen = moves_in(46.0, SLOTS_TO_A_QUARTER_PAST_THREE);
        close(of(&behind, 130), height_at(130, 0.2), by_three_fifteen);
        assert_eq!(of(&behind, 360), None);
    }
}

fn fading(day: Day, bell: &mut Bell, lively: f64) -> MadeDay {
    let mut made = made_day(day, bell, (1.0, 0.0, 0.1));
    let steps: Vec<f64> = made.logs.windows(2).map(|two| two[1] - two[0]).collect();
    for (at, step) in steps.iter().enumerate() {
        let still = 0.5_f64.powf(at as f64 / 60.0);
        made.logs[at + 1] = made.logs[at] + (lively * still).exp() * step;
    }
    made
}

#[test]
fn where_liveliness_fades_the_rest_of_a_day_is_expected_alike_after_calm_and_lively_mornings() {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let mut bell = Bell::new(17);
    let days = dates[..130].windows(4).map(|four| {
        let lively = 0.6 * bell.drawn();
        fading(left(four[0], four[3], 3), &mut bell, lively)
    });
    let days = days.collect();
    let world = World::of(&dates, days);
    let today = left(dates[140], dates[141], 1);
    let behind = world.behind(today, REMEMBERS);
    for from in [60, 150] {
        let rest = behind.rest_of_the_day(from).unwrap();
        let mut of = |lively: f64| {
            let apart = (0..200).map(|_| {
                let made = fading(today, &mut bell, lively);
                let spot: Vec<Option<f64>> = made.logs.iter().map(|log| Some(log.exp())).collect();
                let vix = vec![Some(VIX); spot.len()];
                let whole = Walk::of(today.date, &spot, &vix, Some(VIX));
                let so_far = Walk::of(today.date, &spot[..=from], &vix, Some(VIX));
                let came = whole.squares(from, 375).sqrt();
                (came / behind.expected(&rest, &so_far, VIX / 100.0)).ln()
            });
            apart.sum::<f64>() / 200.0
        };
        let (calm, lively) = (of(-0.8), of(0.8));
        assert!((calm - lively).abs() < 0.07, "{from}: {calm} {lively}");
        assert!((calm + lively).abs() < 0.1, "{from}: {calm} {lively}");
    }
}

#[test]
fn a_named_day_comes_with_the_trading_day_before_it() {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let (_, behind) = with_one(1, |_| {});
    let of = |date: Date| {
        let (day, before) = behind.named(date)?;
        Some((day.date, before.map(|walk| walk.date)))
    };
    assert_eq!(of(dates[70]), Some((dates[70], Some(dates[69]))));
    assert_eq!(of(dates[0]), Some((dates[0], None)));
    assert_eq!((of(dates[140]), of(dates[141])), (None, None));
}

#[test]
fn a_past_day_is_told_again_by_the_clock_of_its_own_day() {
    let (mut world, _) = with_one(1, |_| {});
    world.past = a_clock_that_changes(date!(2022 - 05 - 16));
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let today = left(dates[140], dates[141], 1);
    let behind = world.behind(today, REMEMBERS);
    let own = behind.by_their_own_clocks(&world.table(), &world.around());
    let ([Some(own)], [then]) = (&own[..], behind.alike()) else {
        panic!("one day is alike and its own clock is known");
    };
    let day = world.days[own.walk].day;
    let timed = world.timed(day);
    assert_eq!(own.left, minutes_left(&timed.clock, timed.hours.open, 375));
    assert_eq!(own.walk, then.walk);
    assert!((own.left[100] - then.left[100]).abs() > 0.01);
    let height = |then: &Then| then.height(100).unwrap();
    let same = height(own) * own.left[100].sqrt() / (height(then) * then.left[100].sqrt());
    assert!((same - 1.0).abs() < 1e-12);
}

fn behind_by(world: &World, (table, today): (&PastTable, Day), form: Form) -> Behind {
    let timed = world.timed(today);
    Behind::of((today, &timed), table, &world.around(), &[], form).unwrap()
}

#[test]
fn by_its_own_clock_a_day_lends_what_the_rule_missed_in_its_own_time() {
    let (mut world, _) = with_one(1, |day| day.logs[120] = day.logs[60]);
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let today = left(dates[140], dates[141], 1);
    let forms = [false, true].map(|own_clock| Form {
        own_clock,
        ..REMEMBERS
    });
    let run = Run { from: 60, to: 120 };
    let lent = |behind: &Behind, then: &Then| behind.lent(then, run, run.from, &RULE);

    world.past = a_clock_that_changes(date!(2022 - 05 - 16));
    let [plain, own] = forms.map(|form| world.behind(today, form));
    let told = plain.by_their_own_clocks(&world.table(), &world.around());
    let ([Some(told)], [then]) = (&told[..], own.alike()) else {
        panic!("one day is alike and its own clock is known");
    };
    let (before, after) = (lent(&plain, then).unwrap(), lent(&own, then).unwrap());
    assert_eq!(after, lent(&plain, told).unwrap());
    let index = |lent: &Lent| [lent.size, lent.moved, lent.vix];
    assert_eq!(index(&before), index(&after));
    let shrinks = |then: &Then| (then.left[run.to] / then.left[run.from]).ln() / 2.0;
    let part = |lent: &Lent| f64::from(*lent.own.last().unwrap()).ln();
    let clocks = shrinks(told) - shrinks(then);
    assert!(clocks.abs() > 0.005, "{clocks}");
    let moved = part(&before) - part(&after);
    assert!(
        (0.8..1.2).contains(&(moved / clocks)),
        "{moved} for {clocks}"
    );

    let table = world.table();
    world.past = a_clock_from(date!(2022 - 05 - 02), date!(2022 - 05 - 16));
    let [plain, own] = forms.map(|form| behind_by(&world, (&table, today), form));
    assert!(lent(&plain, then).is_some());
    assert_eq!(lent(&own, then), None, "that day has no clock of its own");
    assert_eq!(plain.left_out, []);
    assert_eq!(own.left_out, [(dates[70], "no_clock_of_its_own")]);
}

#[test]
fn the_index_keeps_its_days_where_the_smile_is_told_by_each_day_s_own_clock() {
    let mut world = a_market_that_wakes(60);
    let changes = date!(2022 - 05 - 16);
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let today = made_day(
        left(dates[140], dates[141], 1),
        &mut Bell::new(5),
        (1.0, 0.0, 0.0),
    );
    let since = |first: Date| a_clock_from(first, changes);
    let every_day_has_one = [
        (since(date!(2021 - 12 - 01)), true),
        (since(date!(2022 - 03 - 01)), false),
    ];
    let table = world.table();
    for (clocks, every_day_has_one) in every_day_has_one {
        world.past = clocks;
        let known = world.known(&today, 60);
        let drawn = |form: Form| {
            let behind = behind_by(&world, (&table, today.day), form);
            paths(&known, &behind, &RULE, DICE).unwrap()
        };
        for (form, own) in [WHOLE, LIKE_AN_HOUR].into_iter().zip(BY_ITS_OWN_CLOCK) {
            let (before, after) = (drawn(form), drawn(own));
            let last = before.minutes() - 1;
            assert!((0..=last).all(|at| before.spot(at) == after.spot(at)));
            assert_ne!(before.height(last), after.height(last), "{own:?}");
            for (before, after) in before.runs.iter().zip(&after.runs) {
                assert_eq!(before.taken, after.taken);
                assert_eq!(before.smiles == after.smiles, every_day_has_one);
                assert_eq!(before.smile_days == after.smile_days, every_day_has_one);
            }
        }
    }
}
