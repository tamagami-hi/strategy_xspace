use super::*;

pub(crate) fn growth(times: f64) -> Growth {
    let gain = PLACES.map(|place| 0.02 * times * place.abs().min(2.0) - 0.002 * place);
    Growth {
        level: PLACES.map(|place| 0.05 * place * place - 0.06 * place),
        gain,
    }
}

const HEIGHT: f64 = 0.008;

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-15, "{found} for {expected}");
}

#[test]
fn a_usual_smile_becomes_the_usual_smile_of_the_later_time() {
    let grown = growth(1.5);
    let (then, later) = (gone(0.64), gone(0.16));
    let one_move = |gone: f64| 1.0 + (grown.standing(gone)[4] + grown.standing(gone)[7]) / 2.0;
    let lower = HEIGHT * one_move(then) / one_move(later);
    assert!(lower < HEIGHT);
    near(HEIGHT + grown.gained(HEIGHT, (then, later), 0.0), lower);
    for (place, heights) in PLACES.into_iter().enumerate() {
        let x = heights * lower;
        let now = HEIGHT * (1.0 + grown.above(x / HEIGHT, then));
        let gained = grown.gained(HEIGHT, (then, later), x);
        near(now + gained, lower * (1.0 + grown.standing(later)[place]));
    }
}

#[test]
fn one_usual_move_away_the_mean_of_both_sides_hardly_moves() {
    let of = |x| growth(1.5).gained(HEIGHT, (gone(0.64), gone(0.16)), x);
    let mean = (of(HEIGHT) + of(-HEIGHT)) / 2.0;
    assert!(mean.abs() < 0.2 * of(0.0).abs(), "{mean} {}", of(0.0));
    assert!(of(2.0 * HEIGHT) > 0.0 && of(-2.0 * HEIGHT) > 0.0);
}

#[test]
fn between_two_places_it_is_a_line_through_nothing_at_the_money_and_beyond_the_last_it_stays() {
    let grown = growth(1.0);
    let at = |place: usize| grown.standing(0.7)[place];
    near(grown.above(0.0, 0.7), 0.0);
    near(grown.above(0.25, 0.7), at(6) / 2.0);
    near(grown.above(-0.25, 0.7), at(5) / 2.0);
    near(grown.above(-0.5, 0.7), at(5));
    near(grown.above(0.5, 0.7), at(6));
    near(grown.above(1.75, 0.7), (at(8) + at(9)) / 2.0);
    near(grown.above(-3.5, 0.7), (at(0) + at(1)) / 2.0);
    for (heights, last) in [(-4.0, 0), (-7.0, 0), (4.0, 11), (5.5, 11)] {
        near(grown.above(heights, 0.7), at(last));
    }
}

#[test]
fn without_a_gain_or_with_no_time_gone_nothing_is_added() {
    let still = Growth {
        gain: [0.0; PLACES.len()],
        ..growth(1.0)
    };
    for x in [-0.05, -0.003, 0.0, 0.001, 0.02] {
        near(still.gained(HEIGHT, (gone(0.9), gone(0.2)), x), 0.0);
        near(growth(1.0).gained(HEIGHT, (gone(0.9), gone(0.9)), x), 0.0);
    }
}

#[test]
fn it_is_held_in_ten_thousandths_and_comes_back_as_it_was() {
    let mut held = growth(1.0);
    held.gain = held.gain.map(|gain| (gain * 1e4).round() / 1e4);
    held.level = held.level.map(|level| (level * 1e4).round() / 1e4);
    assert_eq!(Grows::of(held).growth(), held);
    let mut other = held;
    other.gain[3] += 1e-5;
    assert_eq!(Grows::of(other), Grows::of(held));
    other.gain[3] += 1e-3;
    assert!(Grows::of(other) != Grows::of(held));
}
