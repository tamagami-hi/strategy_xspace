use super::*;
use time::macros::date;

fn left(days_left: usize) -> Day {
    Day {
        date: date!(2023 - 03 - 01),
        expiry: date!(2023 - 03 - 02),
        days_left,
    }
}

#[test]
fn the_groups_are_the_last_hour_the_expiry_day_one_day_left_and_more() {
    let settles = 100_000;
    let group = |days_left, start| Group::of(&left(days_left), settles, start);
    assert_eq!(group(0, settles - 3_601), Group::ExpiryDay);
    assert_eq!(group(0, settles - 3_600), Group::LastHour);
    assert_eq!(group(1, settles - 60), Group::OneLeft);
    assert_eq!(group(2, 0), Group::More);
    assert_eq!(group(7, 0), Group::More);
}

#[test]
fn a_group_s_neighbours_lie_first_away_from_the_expiry_and_then_towards_it() {
    let order = |group: Group| group.neighbours().collect::<Vec<Group>>();
    assert_eq!(order(Group::LastHour), Group::ALL);
    assert_eq!(
        order(Group::OneLeft),
        [
            Group::OneLeft,
            Group::More,
            Group::ExpiryDay,
            Group::LastHour
        ]
    );
}

#[test]
fn every_form_and_every_key_has_its_own_place() {
    let forms: Vec<usize> = Form::all().map(Form::at).collect();
    assert_eq!(forms, (0..Form::COUNT).collect::<Vec<usize>>());
    let keys: Vec<usize> = Key::all().map(Key::at).collect();
    assert_eq!(keys, (0..Key::COUNT).collect::<Vec<usize>>());
    let mut names: Vec<&str> = Form::all().map(Form::name).collect();
    names.dedup();
    assert_eq!(names.len(), 9);
    assert_eq!(names[6..], ["c_one", "c_calm_nervous", "c_grows"]);
    assert_eq!(
        Shape::Slope.rule(1.4),
        Shape::Slope.timed(Alone::NOTHING, 1.4)
    );
}

#[test]
fn a_time_after_the_start_ends_by_the_close_or_is_not_judged() {
    let close = 100_000;
    assert_eq!(After::Sixty.end(close - 3_600, close), Some(close));
    assert_eq!(After::Sixty.end(close - 3_599, close), None);
    assert_eq!(After::Close.end(close - 60, close), Some(close));
    assert_eq!(After::Close.end(close, close), None);
    assert_eq!(After::Long.end(0, close), Some(135 * 60));
}

#[test]
fn a_dial_is_one_value_two_by_vix_or_grows_with_the_move() {
    assert_eq!(Dial::One { dial: 1.4 }.at(30.0, 5.0), 1.4);
    let split = Dial::CalmAndNervous {
        vix_limit: 14.0,
        calm: 1.0,
        nervous: 2.0,
    };
    assert_eq!((split.at(14.0, 0.0), split.at(14.1, 0.0)), (1.0, 2.0));
    let grows = Dial::GrowsWithTheMove {
        level: 1.0,
        growth: 0.5,
    };
    assert_eq!(grows.at(10.0, 2.0), 2.0);
}
