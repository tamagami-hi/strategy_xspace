use super::*;
use crate::live::keeper::tests::{fresh, of_the_day};
use crate::live::keeper::{Keeper, When};
use crate::live::recorder::Recorder;
use crate::live::support::*;

const LOW: i64 = 2_450_000;
const HIGH: i64 = 2_455_000;

fn heard(last: i64, at: u64) -> Option<Quote> {
    Some(Quote {
        last: Some(last),
        heard: Some(at),
    })
}

fn joined() -> Keeper {
    let mut keeper = Keeper::of(of_the_day());
    keeper.join(LOW, [true, true], open() - 1);
    keeper.join(HIGH, [true, false], open() - 1);
    keeper
}

#[test]
fn the_line_tells_every_strike_it_follows_with_the_second_each_price_is_of() {
    let mut keeper = joined();
    assert_eq!(keeper.quotes(), None);
    keeper.hear_vix(1_250, fresh(open()));
    keeper.hear_index(2_451_200, fresh(open()));
    keeper.hear_leg((LOW, Side::Call), (9_000, 75), fresh(open()));
    let quotes = keeper.quotes().unwrap();
    assert_eq!(
        (quotes.expiry, quotes.second),
        (of_the_day().expiry, open() + 1)
    );
    assert_eq!((quotes.index, quotes.vix), (Some(2_451_200), Some(1_250)));
    let silent = Some(Quote::default());
    assert_eq!(
        quotes.strikes,
        [
            (LOW, [heard(9_000, open()), silent]),
            (HIGH, [silent, None])
        ]
    );
    keeper.hear_leg((HIGH, Side::Call), (6_000, 150), fresh(open() + 3));
    let quotes = keeper.quotes().unwrap();
    assert_eq!(quotes.second, open() + 4);
    assert_eq!(quotes.strikes[0].1[0], heard(9_000, open()));
    assert_eq!(quotes.strikes[1].1[0], heard(6_000, open() + 3));
}

#[test]
fn a_price_of_before_keeps_its_own_second_and_never_makes_the_line_new() {
    let mut keeper = joined();
    let old = When {
        at: open() - 40,
        second: open() + 9,
        is_fresh: false,
    };
    keeper.hear_leg((LOW, Side::Put), (8_000, 75), old);
    assert_eq!(keeper.quotes(), None);
    keeper.hear_leg((LOW, Side::Call), (7_500, 0), fresh(open() + 10));
    let quotes = keeper.quotes().unwrap();
    assert_eq!((quotes.second, quotes.index), (open() + 11, None));
    let untraded = Some(Quote {
        last: None,
        heard: Some(open() + 10),
    });
    assert_eq!(quotes.strikes[0].1, [untraded, heard(8_000, open() - 40)]);
}

#[test]
fn an_index_that_fell_silent_is_unknown_while_the_options_go_on() {
    let mut keeper = joined();
    keeper.hear_index(2_451_200, fresh(open()));
    for (second, expected) in [(4, Some(2_451_200)), (5, None)] {
        keeper.hear_leg((LOW, Side::Call), (9_000, 75), fresh(open() + second));
        assert_eq!(keeper.quotes().unwrap().index, expected, "{second}");
    }
}

#[test]
fn a_strike_that_is_left_is_told_no_more() {
    let mut keeper = joined();
    keeper.hear_leg((LOW, Side::Call), (9_000, 75), fresh(open()));
    keeper.leave(LOW, open() + 1);
    let strikes = keeper.quotes().unwrap().strikes;
    assert_eq!(strikes, [(HIGH, [Some(Quote::default()), None])]);
}

#[test]
fn the_recorders_file_tells_its_newest_row_and_not_how_old_a_price_is() {
    let running = Running::empty();
    let mut recorder = Recorder::of(running.path().into(), asked());
    assert_eq!(recorder.quotes(), None);
    running.write(1, &raw_of(&every_second(0, 71), EXPIRY));
    recorder.read_on(open() + 71).unwrap();
    let quotes = recorder.quotes().unwrap();
    assert_eq!(quotes.expiry.to_string(), EXPIRY);
    let (index, vix) = indices_at(70, 0);
    assert_eq!(quotes.second, open() + 70);
    assert_eq!((quotes.index, quotes.vix), (Some(index), Some(vix)));
    let legs = legs_at(70, 0);
    assert_eq!(quotes.strikes.len(), legs.len());
    for ((strike, sides), (listed, call, put)) in quotes.strikes.iter().zip(&legs) {
        assert_eq!(strike, listed);
        for (quote, cell) in sides.iter().zip([call, put]) {
            let last = Some(cell.ltp).filter(|paise| *paise > 0);
            assert_eq!(*quote, Some(Quote { last, heard: None }));
        }
    }
}
