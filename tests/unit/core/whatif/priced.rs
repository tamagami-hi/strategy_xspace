use super::*;
use crate::whatif::behind::named_tests::moves_of;
use crate::whatif::behind::tests::{MadeDay, REMEMBERS, World, left, made_day, others};
use crate::whatif::made::weekdays;
use crate::whatif::price::tests::{Play, play};
use crate::whatif::walk::tests::Bell;
use time::macros::date;

const FROM: usize = 60;
const LEFT: usize = 375 - FROM;
const HEIGHT: f64 = 0.0085;
const SLOTS_LEFT: f64 = LEFT as f64 / 5.0;
const DAYS: usize = 40;

fn near(found: f64, expected: f64, within: f64) {
    assert!(
        (found / expected - 1.0).abs() < within,
        "{found} {expected}"
    );
}

fn closing_at(closes: &[f32]) -> Paths {
    let start = 25_000.0_f32;
    let mut spots = [start].repeat(closes.len() * LEFT);
    spots.extend(closes.iter().map(|close| start * close));
    let ones = vec![1.0; spots.len()];
    Paths::of(FROM, closes.len(), [spots, ones.clone(), ones])
}

#[test]
fn both_sides_are_the_average_distance_to_the_close_whichever_way_it_goes() {
    let Play { world, today } = play(1);
    let (known, behind) = (
        world.known(&today, FROM),
        world.behind(today.day, REMEMBERS),
    );
    let of = |closes: &[f32]| expected(&known, &behind, &closing_at(closes), 1).unwrap();
    let found = of(&[1.01, 0.998, 1.0005, 0.97, 1.003]);
    let (width, steps) = (HEIGHT * moves_of(SLOTS_LEFT), 100_000);
    let bell = |at: usize| (at as f64 + 0.5) * 8.0 / steps as f64;
    let weight = |away: f64| (-away * away / 2.0).exp();
    let away: f64 = (0..steps).map(|at| bell(at) * weight(bell(at))).sum();
    let all: f64 = (0..steps).map(|at| weight(bell(at))).sum();
    near(found.options, width * away / all, 0.002);
    near(
        found.paths,
        (0.01 + 0.002 + 0.0005 + 0.03 + 0.003) / 5.0,
        0.001,
    );
    let one_ended_where_it_began = of(&[1.01, 0.998, 1.0005, f32::NAN, 1.003]);
    near(
        one_ended_where_it_began.paths,
        (0.01 + 0.002 + 0.0005 + 0.003) / 5.0,
        0.001,
    );
}

struct Graded {
    world: World,
    today: MadeDay,
}

fn at_height(away: f64) -> Vec<f64> {
    vec![HEIGHT * away.exp(); 376]
}

fn graded(away: impl Fn(f64) -> f64) -> Graded {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let mut bell = Bell::new(5);
    let mut days = others(&dates[..130], &mut bell);
    let of = |at: usize| left(dates[at], dates[at + 1], 1);
    let one = made_day(of(140), &mut bell, (1.0, 0.0, 0.0));
    for place in 0..DAYS {
        let at = 3 * place;
        days[at] = MadeDay {
            day: of(at),
            heights: at_height(away(place as f64)),
            ..one.clone()
        };
    }
    Graded {
        world: World::of(&dates, days),
        today: one,
    }
}

impl Graded {
    fn further_apart(&self, away: f64) -> Result<bool, NotPriced> {
        let today = MadeDay {
            heights: at_height(away),
            ..self.today.clone()
        };
        let known = self.world.known(&today, FROM);
        let behind = self.world.behind(today.day, REMEMBERS);
        let found = expected(&known, &behind, &closing_at(&[1.0]), DAYS);
        found.unwrap().further_apart
    }
}

#[test]
fn options_and_formula_are_far_apart_when_95_of_100_past_days_had_them_closer() {
    let away = |place: f64| 1.0 + 0.05 * place;
    let mut wide = graded(away);
    assert_eq!(wide.further_apart(away(36.5)), Ok(false));
    assert_eq!(wide.further_apart(away(37.5)), Ok(true));
    wide.world.days[3].unread = vec![FROM];
    let few = wide.further_apart(away(37.5)).unwrap_err();
    assert_eq!(few, NotPriced::NotKnown(NotKnown::FewPastDays(DAYS - 1)));
    assert_eq!(few.name(), "few_past_days");
    let near = graded(|place| 0.005 * place);
    assert_eq!(near.further_apart(-1.0), Ok(true));
}

fn zigzag() -> Vec<f32> {
    let level = |at: usize| match (at % 5, at / 5 % 2) {
        (0, odd) => 25_000.0 * (0.001 * odd as f32).exp(),
        (between, _) => 25_000.0 + 40.0 * between as f32,
    };
    (0..=LEFT).map(level).collect()
}

#[test]
fn a_line_s_own_move_is_read_in_steps_of_five_minutes_to_where_it_ends() {
    let Play { world, today } = play(1);
    let (known, behind) = (
        world.known(&today, FROM),
        world.behind(today.day, REMEMBERS),
    );
    let of = |levels: &[f32]| priced_in(&known, &behind, levels);
    let check = |levels: &[f32], steps: f64, slots: f64| {
        let found = of(levels).unwrap();
        let (moved, priced) = (0.001 * steps.sqrt(), HEIGHT * moves_of(slots));
        near(found.moved, moved, 0.001);
        near(found.priced, priced, 0.002);
        near(found.times(), moved / priced, 0.003);
    };
    let mut levels = zigzag();
    check(&levels, SLOTS_LEFT, SLOTS_LEFT);
    check(&levels[..=30], 6.0, 6.0);
    levels[102] = levels[105];
    levels[103..].fill(f32::NAN);
    check(&levels, 21.0, 20.4);
    levels[51] = f32::NAN;
    check(&levels, 21.0, 20.4);
    levels[50] = f32::NAN;
    assert_eq!(of(&levels).map_err(NotPriced::name), Err("no_index"));
    let nothing_yet = of(&levels[..1]).map_err(NotPriced::name);
    assert_eq!(nothing_yet, Err("not_reached_yet"));
}

#[test]
fn once_the_settlement_s_average_has_begun_no_price_says_a_volatility() {
    let Play { world, today } = play(0);
    let behind = world.behind(today.day, REMEMBERS);
    let of = |at: usize| {
        let known = world.known(&today, at);
        let whole = expected(&known, &behind, &closing_at(&[1.0]), 1);
        let line = priced_in(&known, &behind, &[25_000.0, 25_010.0]);
        [whole.err(), line.err()].map(|why| why.map(NotPriced::name))
    };
    assert_eq!(of(345), [None, None]);
    assert_eq!(of(346), [Some("part_of_the_settlement_is_known"); 2]);
}

#[test]
fn with_less_than_half_an_hour_left_nothing_is_held_against_other_days() {
    let Play { world, today } = play(1);
    let behind = world.behind(today.day, REMEMBERS);
    let of = |at: usize| {
        let known = world.known(&today, at);
        let whole = expected(&known, &behind, &closing_at(&[1.0]), 1).unwrap();
        assert!(whole.options > 0.0);
        whole.further_apart.map_err(NotPriced::name)
    };
    assert!(of(345).is_ok());
    assert_eq!(of(346), Err("under_30_minutes_left"));
}

#[test]
fn what_came_after_the_minute_changes_nothing_of_what_was_expected_at_it() {
    let Graded { world, today } = graded(|place| 0.005 * place);
    let of = |day: &MadeDay| {
        let known = world.known(day, FROM);
        let behind = world.behind(day.day, REMEMBERS);
        let whole = expected(&known, &behind, &closing_at(&[1.0, 1.002]), DAYS).unwrap();
        (whole, priced_in(&known, &behind, &zigzag()).unwrap())
    };
    let other_from = |minute: usize| {
        let mut other = today.clone();
        for at in minute..=375 {
            other.logs[at] += 0.004;
            other.heights[at] *= 1.5;
        }
        other
    };
    let told = of(&today);
    assert_eq!(of(&other_from(FROM + 1)), told);
    assert_ne!(of(&other_from(FROM)), told);
}
