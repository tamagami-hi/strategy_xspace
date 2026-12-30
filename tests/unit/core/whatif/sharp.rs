use super::*;

const RISES: [f64; 7] = [100.0, 105.0, 130.0, 155.0, 160.0, 150.0, 140.0];

fn sharp(way: Way, began: usize, furthest: usize) -> Option<Sharp> {
    Some(Sharp {
        way,
        began,
        furthest,
    })
}

fn after(more: &[f64]) -> Option<Sharp> {
    let levels: Vec<f64> = RISES.iter().chain(more).copied().collect();
    let turned: Vec<f64> = levels.iter().map(|level| 1_000.0 - level).collect();
    let (rise, fall) = (last_sharp(&levels), last_sharp(&turned));
    let other = |way: Way| match way {
        Way::Fall => Way::Rise,
        Way::Rise => Way::Fall,
    };
    let mirrored = fall.map(|fall| Sharp {
        way: other(fall.way),
        ..fall
    });
    assert_eq!(rise, mirrored, "{levels:?}");
    rise
}

#[test]
fn a_sharp_move_begins_at_the_last_minute_near_its_turn_and_goes_to_its_furthest_point() {
    assert_eq!(last_sharp(&[]), None);
    assert_eq!(last_sharp(&RISES[..3]), None);
    assert_eq!(last_sharp(&RISES[..4]), sharp(Way::Rise, 1, 3));
    assert_eq!(after(&[]), sharp(Way::Rise, 1, 4));
    assert_eq!(after(&[]).map(Sharp::took), Some(3));
    assert_eq!(last_sharp(&[100.0, 111.0, 150.0]), sharp(Way::Rise, 0, 2));
    assert_eq!(last_sharp(&[100.0, 110.0, 150.0]), sharp(Way::Rise, 1, 2));
    assert_eq!(last_sharp(&[100.0, 110.0, 149.9]), None);
}

#[test]
fn it_is_counted_from_the_lowest_or_highest_level_since_the_last_turn() {
    let first = [100.0, 80.0, 95.0, 125.0];
    assert_eq!(last_sharp(&first), None);
    let levels = [100.0, 80.0, 95.0, 130.0];
    assert_eq!(last_sharp(&levels), sharp(Way::Rise, 1, 3));
    let falls = [100.0, 120.0, 95.0, 70.0];
    assert_eq!(last_sharp(&falls), sharp(Way::Fall, 1, 3));
}

#[test]
fn it_goes_on_until_half_of_it_is_taken_back_and_at_the_latest_fifty_points() {
    assert_eq!(after(&[130.5, 165.0]), sharp(Way::Rise, 1, 8));
    assert_eq!(after(&[130.0, 165.0]), sharp(Way::Rise, 1, 4));
    let small = [100.0, 150.0, 125.1, 151.0];
    assert_eq!(last_sharp(&small), sharp(Way::Rise, 0, 3));
    let small = [100.0, 150.0, 125.0, 151.0];
    assert_eq!(last_sharp(&small), sharp(Way::Rise, 0, 1));
    let large = [100.0, 300.0, 250.1, 301.0];
    assert_eq!(last_sharp(&large), sharp(Way::Rise, 0, 3));
    let large = [100.0, 300.0, 250.0, 260.0];
    assert_eq!(last_sharp(&large), sharp(Way::Fall, 1, 2));
}

#[test]
fn a_new_way_of_less_than_fifty_points_leaves_the_old_move_the_last_one() {
    assert_eq!(after(&[130.0, 111.0]), sharp(Way::Rise, 1, 4));
    assert_eq!(after(&[130.0, 110.0]), sharp(Way::Fall, 5, 8));
    assert_eq!(after(&[130.0, 120.0, 169.0]), sharp(Way::Rise, 1, 4));
    assert_eq!(after(&[130.0, 120.0, 170.0]), sharp(Way::Rise, 8, 9));
}
