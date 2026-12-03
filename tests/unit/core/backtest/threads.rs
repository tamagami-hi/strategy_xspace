use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn work(item: &mut u32) -> Result<(), RunError> {
    assert_ne!(*item, 3, "a trial bug on item {item}");
    *item += 10;
    Ok(())
}

#[test]
fn a_panicking_item_fails_the_work_naming_the_panic_at_one_thread_or_many() {
    for threads in [1, 2, 4] {
        let mut items = vec![1, 2, 3, 4];
        let ended = catch_unwind(AssertUnwindSafe(|| each(&mut items, threads, work)));
        match ended {
            Ok(Err(RunError::Unsupported(reason))) => {
                assert!(
                    reason.contains("a trial bug on item 3"),
                    "{threads}: {reason}"
                )
            }
            Ok(other) => panic!("{threads} threads: {other:?}"),
            Err(_) => panic!("{threads} threads: the panic escaped"),
        }
    }
}

#[test]
fn every_item_is_worked_once_when_none_panics() {
    for threads in [1, 2, 4] {
        let mut items = vec![1, 2, 4, 5];
        each(&mut items, threads, work).unwrap();
        assert_eq!(items, vec![11, 12, 14, 15], "{threads} threads");
    }
}

#[test]
fn every_thread_is_joined_and_the_first_panic_named_when_more_than_one_panics() {
    let failing_from_three = |item: &mut u32| {
        assert!(*item < 3, "a trial bug on item {item}");
        Ok(())
    };
    let mut items = vec![3, 1, 4, 1];
    let ended = catch_unwind(AssertUnwindSafe(|| each(&mut items, 2, failing_from_three)));
    match ended {
        Ok(Err(RunError::Unsupported(reason))) => {
            assert!(reason.contains("a trial bug on item 3"), "{reason}");
            assert!(!reason.contains("item 4"), "{reason}");
        }
        Ok(other) => panic!("{other:?}"),
        Err(_) => panic!("a second panic escaped the scope"),
    }
}
