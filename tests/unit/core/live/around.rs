use super::*;

const STEP: i64 = 5_000;

fn listed(strikes: i64) -> BTreeMap<i64, Tokens> {
    let pair = |at: i64| (at * STEP, [Some(2 * at as u32), Some(2 * at as u32 + 1)]);
    (1..=strikes).map(pair).collect()
}

fn ends(around: &Around) -> (i64, i64) {
    let held = around.held();
    (held.first().unwrap() / STEP, held.last().unwrap() / STEP)
}

#[test]
fn fifty_strikes_a_side_of_the_nearest_one_join() {
    let mut around = Around::default();
    let listed = listed(300);
    let change = around.follow(&listed, 100 * STEP + 2_400, 2_900).unwrap();
    assert_eq!((change.joined.len(), change.left.len()), (101, 0));
    assert_eq!(ends(&around), (50, 150));
    assert_eq!(instruments(&listed, around.held()), 202);
    let mut above = Around::default();
    above.follow(&listed, 100 * STEP + 2_600, 2_900).unwrap();
    assert_eq!(ends(&above), (51, 151));
}

#[test]
fn at_an_end_of_the_list_there_are_as_many_as_there_are() {
    for (money, expected) in [(0, (1, 51)), (900 * STEP, (250, 300))] {
        let mut around = Around::default();
        around.follow(&listed(300), money, 2_900).unwrap();
        assert_eq!(ends(&around), expected);
    }
    let nothing = Around::default().follow(&BTreeMap::new(), 5, 2_900);
    assert_eq!(nothing, Ok(Change::default()));
}

#[test]
fn new_strikes_join_when_the_money_has_moved_by_ten_and_the_old_ones_stay() {
    let (mut around, listed) = (Around::default(), listed(300));
    around.follow(&listed, 100 * STEP, 2_900).unwrap();
    let still = around.follow(&listed, 109 * STEP, 2_900).unwrap();
    assert_eq!(still, Change::default());
    let moved = around.follow(&listed, 110 * STEP, 2_900).unwrap();
    let joined: Vec<i64> = (151..=160).map(|at| at * STEP).collect();
    assert_eq!(
        moved,
        Change {
            joined,
            left: Vec::new()
        }
    );
    assert_eq!(ends(&around), (50, 160));
    let back = around.follow(&listed, 100 * STEP, 2_900).unwrap();
    assert_eq!(back, Change::default());
    let below = around.follow(&listed, 90 * STEP, 2_900).unwrap();
    assert_eq!(below.joined.len(), 10);
    assert_eq!(ends(&around), (40, 160));
}

#[test]
fn when_there_is_no_room_the_strikes_farthest_from_the_money_leave() {
    let (mut around, listed) = (Around::default(), listed(300));
    around.follow(&listed, 100 * STEP, 210).unwrap();
    let moved = around.follow(&listed, 120 * STEP, 210).unwrap();
    assert_eq!(moved.joined.len(), 20);
    let left: Vec<i64> = (50..=65).map(|at| at * STEP).collect();
    assert_eq!(moved.left, left);
    assert_eq!(ends(&around), (66, 170));
    assert_eq!(instruments(&listed, around.held()), 210);
}

#[test]
fn a_window_that_does_not_fit_is_refused_and_what_is_held_stays() {
    let (mut around, listed) = (Around::default(), listed(300));
    around.follow(&listed, 100 * STEP, 202).unwrap();
    let refused = around.follow(&listed, 120 * STEP, 201);
    let too_many = TooMany {
        asked: 202,
        room: 201,
    };
    assert_eq!(refused, Err(too_many));
    assert_eq!(ends(&around), (50, 150));
}
