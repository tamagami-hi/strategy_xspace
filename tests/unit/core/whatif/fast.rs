use super::*;

const OPEN: u64 = 33_300;
const HOURS: Hours = Hours {
    open: OPEN,
    close: OPEN + 375 * 60,
};

fn minutes(price: impl Fn(u64) -> f64) -> Minutes {
    Minutes::made(
        [],
        (1..=375).map(|minute| (OPEN + minute * 60, price(minute))),
    )
}

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-12, "{found} for {expected}");
}

#[test]
fn a_fall_is_counted_from_the_highest_close_of_the_sixty_minutes_before() {
    let slow = minutes(|minute| match minute {
        100 => 25_200.0,
        161 => 24_900.0,
        _ => 25_000.0,
    });
    near(
        largest_within_an_hour(&slow, HOURS, Way::Fall),
        200.0 / 25_200.0,
    );
    let quick = minutes(|minute| match minute {
        100 => 25_200.0,
        160 => 24_900.0,
        _ => 25_000.0,
    });
    near(
        largest_within_an_hour(&quick, HOURS, Way::Fall),
        300.0 / 25_200.0,
    );
}

#[test]
fn a_rise_is_the_same_upwards_and_a_steady_day_is_neither() {
    let up = minutes(|minute| 25_000.0 + 2.0 * minute as f64);
    near(
        largest_within_an_hour(&up, HOURS, Way::Rise),
        120.0 / 25_002.0,
    );
    near(largest_within_an_hour(&up, HOURS, Way::Fall), 0.0);
}

#[test]
fn a_start_s_next_hour_holds_the_furthest_level_reached_not_the_last() {
    let there_and_back = minutes(|minute| match minute {
        120..=130 => 24_800.0,
        _ => 25_000.0,
    });
    let start = OPEN + 100 * 60;
    let furthest = |way| largest_in_the_next_hour(&there_and_back, start, way);
    near(furthest(Way::Fall).unwrap(), 200.0 / 25_000.0);
    near(furthest(Way::Rise).unwrap(), 0.0);
    assert_eq!(
        largest_in_the_next_hour(&there_and_back, OPEN, Way::Fall),
        None
    );
}
