use super::*;

#[test]
fn unset_counts_keep_two_per_second_threads_and_one_candle_thread() {
    let threads = Threads::of(None, None, 8);
    assert_eq!(
        threads,
        Threads {
            seconds: 2,
            candles: 1
        }
    );
}

#[test]
fn set_counts_are_used_up_to_the_cores_the_app_has() {
    assert_eq!(
        Threads::of(Some(5), Some(7), 8),
        Threads {
            seconds: 5,
            candles: 7
        }
    );
    assert_eq!(
        Threads::of(Some(5), Some(7), 6),
        Threads {
            seconds: 5,
            candles: 6
        }
    );
    assert_eq!(
        Threads::of(Some(5), Some(7), 2),
        Threads {
            seconds: 2,
            candles: 2
        }
    );
}

#[test]
fn a_count_below_one_or_no_cores_still_runs_one_thread() {
    assert_eq!(
        Threads::of(Some(0), Some(-3), 0),
        Threads {
            seconds: 1,
            candles: 1
        }
    );
}
