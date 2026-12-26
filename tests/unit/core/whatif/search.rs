use super::*;
use crate::whatif::cells::tests::{judged, market};
use crate::whatif::make::tests::small;

#[test]
fn a_look_counts_the_options_a_rule_cannot_read_and_refuses_a_day_without_any() {
    let mut held = market();
    held.market.strikes_a_side = 6;
    let numbers = small();
    let needed = Needed::by(&[Times::alike(2024, (0, 0))]);
    let day = judged(&held, 0);
    let (mut every, mut outside) = (0, 0);
    let mut missed = Missed::new();
    day.each_pair(numbers.start_every, &mut missed, |pair| {
        for contract in &pair.contracts {
            match contract.reads.are_for_every_rule() {
                true => every += 1,
                false => outside += 1,
            }
        }
    });
    assert!(every > 0 && outside > 0, "{every} {outside}");
    let (looked, cells, ..) = looked_at(&day, &numbers, &needed).unwrap();
    let unread = missed.get(OUTSIDE).copied().unwrap_or_default();
    assert_eq!(looked.missed.get(OUTSIDE), Some(&(unread + outside)));
    let others = |missed: &Missed| {
        let mut missed = missed.clone();
        missed.remove(OUTSIDE);
        missed
    };
    assert_eq!(others(&looked.missed), others(&missed));
    assert!(!cells.cells.is_empty());
    held.market.untraded_in = 1;
    let nothing = looked_at(&judged(&held, 0), &numbers, &needed);
    assert!(matches!(nothing, Err(NO_OPTION)));
}
