use super::*;

#[test]
fn the_results_stand_in_the_items_order_on_any_number_of_threads() {
    let items: Vec<u64> = (0..97).collect();
    let work = |item: &u64| {
        std::thread::sleep(std::time::Duration::from_micros((97 - item) % 7 * 50));
        item * item
    };
    let one = spread(1, &items, work);
    assert_eq!(
        one,
        items.iter().map(|item| item * item).collect::<Vec<_>>()
    );
    for threads in [2, 3, 200] {
        assert_eq!(spread(threads, &items, work), one, "{threads}");
    }
    assert!(spread(3, &[], work).is_empty());
}

#[test]
#[should_panic(expected = "the seventh")]
fn a_work_that_panics_is_not_swallowed() {
    let items: Vec<u64> = (0..10).collect();
    spread(3, &items, |item| assert!(*item != 7, "the seventh"));
}
