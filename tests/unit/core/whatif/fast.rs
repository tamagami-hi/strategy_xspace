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

fn moved(price: impl Fn(u64) -> f64, way: Way) -> Option<[u64; 3]> {
    let found = fast_move(&minutes(price), HOURS, way)?;
    let of = [found.began, found.first_fast, found.furthest];
    Some(of.map(|second| (second - OPEN) / 60))
}

#[test]
fn a_fast_move_begins_at_the_last_of_the_highest_closes_and_ends_at_the_first_furthest_point() {
    let fall = |minute: u64| match minute {
        90 | 100 => 25_200.0,
        ..=119 => 25_150.0,
        120..=129 => 25_020.0,
        130..=139 => 25_000.0,
        140 | 150 => 24_900.0,
        360.. => 24_000.0,
        _ => 24_950.0,
    };
    assert_eq!(moved(fall, Way::Fall), Some([100, 130, 140]));
    assert_eq!(moved(fall, Way::Rise), None);
    let rise = |minute: u64| 50_000.0 - fall(minute);
    assert_eq!(moved(rise, Way::Rise), Some([100, 130, 140]));
    assert_eq!(moved(rise, Way::Fall), None);
}

#[test]
fn a_slow_move_and_a_gap_of_the_night_are_no_fast_move() {
    let slow = |minute: u64| match minute {
        100 => 25_200.0,
        ..=160 => 25_100.0,
        _ => 25_000.0,
    };
    assert_eq!(moved(slow, Way::Fall), None);
    let a_minute_sooner = |minute: u64| match minute {
        160 => 25_000.0,
        _ => slow(minute),
    };
    assert_eq!(moved(a_minute_sooner, Way::Fall), Some([100, 160, 160]));
    let after_a_gap = minutes(|_| 24_000.0);
    let held = after_a_gap.within(OPEN, OPEN + 375 * 60);
    let opened = Minutes::made([(OPEN, 25_000.0)], held);
    assert_eq!(fast_move(&opened, HOURS, Way::Fall), None);
}

#[test]
fn the_furthest_point_leaves_half_an_hour_and_none_is_taken_before_the_rule_begins() {
    let from = |quick: u64| {
        move |minute: u64| match minute {
            m if m < quick => 25_000.0,
            m => 24_800.0 - m as f64 / 10.0,
        }
    };
    assert_eq!(moved(from(300), Way::Fall), Some([299, 300, 345]));
    assert_eq!(moved(from(345), Way::Fall), Some([344, 345, 345]));
    assert_eq!(moved(from(346), Way::Fall), None, "too late");
    let early = |minute: u64| match minute {
        1 => 25_000.0,
        2 | 3 => 24_700.0,
        _ => 24_790.0,
    };
    assert_eq!(moved(early, Way::Fall), Some([1, 2, 5]));
}

fn last(price: impl Fn(u64) -> f64, until: u64, way: Way) -> Option<u64> {
    let known = minutes(price);
    let known = Minutes::made([], known.within(OPEN, OPEN + until * 60));
    last_fast_move(&known, HOURS, way).map(|second| (second - OPEN) / 60)
}

#[test]
fn the_last_fast_move_begins_after_the_furthest_point_of_the_one_before() {
    let falls = |minute: u64| match minute {
        ..=60 => 25_000.0,
        61..=90 => 25_000.0 - 10.0 * (minute - 60) as f64,
        91..=120 => 24_700.0 + 5.0 * (minute - 90) as f64,
        121..=200 => 24_850.0,
        201..=230 => 24_850.0 - 10.0 * (minute - 200) as f64,
        _ => 24_550.0,
    };
    let of = |until| last(falls, until, Way::Fall);
    assert_eq!(
        [of(78), of(79), of(200), of(218)],
        [None, Some(60), Some(60), Some(60)]
    );
    assert_eq!([of(219), of(375)], [Some(200), Some(200)]);
    assert_eq!(last(falls, 375, Way::Rise), None);
    let rises = |minute: u64| 50_000.0 - falls(minute);
    assert_eq!(last(rises, 375, Way::Rise), Some(200));
}

#[test]
fn a_long_fall_that_goes_on_stays_one_move_and_its_beginning_does_not_slide() {
    let on_and_on = |minute: u64| {
        let steps = 25_000.0 - 4.0 * minute as f64;
        steps + if minute.is_multiple_of(10) { 9.0 } else { 0.0 }
    };
    let began = last(on_and_on, 60, Way::Fall).unwrap();
    for until in [90, 150, 240, 375] {
        assert_eq!(last(on_and_on, until, Way::Fall), Some(began), "{until}");
    }
}
