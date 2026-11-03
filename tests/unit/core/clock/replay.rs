use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::support::{fixtures, named};
use crate::clock::Opens;
use crate::clock::sources::{MatrixSource, Sources};
use crate::registry::support::three_roots;
use crate::registry::table::Registry;
use time::macros::date;

const FIRST: u64 = 1_787_802_300;
const LAST: u64 = FIRST + 602;

fn replay(ids: &Registry) -> Replay<'_> {
    let day = DayColumns::open(
        &fixtures().join("archive"),
        named("NIFTY"),
        date!(2026 - 08 - 27),
        &WIRE_ORDER,
    )
    .unwrap();
    Replay::new(View::new(Arc::new(day), ids)).unwrap()
}

fn moved(moved: Option<Moved>) -> Option<(u64, u64)> {
    moved.map(|m| (m.from(), m.to()))
}

#[test]
fn the_only_replay_speeds_are_one_two_five_ten_thirty_and_sixty() {
    assert_eq!(Speed::ALL.map(Speed::multiplier), [1, 2, 5, 10, 30, 60]);
    for multiplier in 0..=65u8 {
        let want = [1, 2, 5, 10, 30, 60].contains(&multiplier);
        assert_eq!(Speed::try_from(multiplier).is_ok(), want, "{multiplier}");
        if want {
            assert_eq!(
                Speed::try_from(multiplier).map(Speed::multiplier),
                Ok(multiplier)
            );
        }
    }
}

#[test]
fn three_wall_ticks_retain_fractional_time_at_one_and_sixty_times_speed() {
    let ids = Registry::default();
    for (speed, seconds) in [(Speed::One, [0, 0, 1]), (Speed::Sixty, [19, 39, 60])] {
        let mut replay = replay(&ids);
        replay.set_speed(speed);
        replay.play();
        for (millis, offset) in [333, 333, 334].into_iter().zip(seconds) {
            replay.tick(Duration::from_millis(millis));
            assert_eq!(replay.second(), FIRST + offset, "{speed:?} {millis}");
            assert_eq!(replay.view().now(), Some(FIRST + offset));
        }
        assert!(replay.is_playing());
        assert_eq!(replay.speed(), speed);
    }
}

#[test]
fn nanosecond_ticks_accumulate_exactly_at_every_allowed_speed() {
    let ids = Registry::default();
    let cases = [
        (Speed::One, [0, 0, 0, 1]),
        (Speed::Two, [0, 0, 1, 2]),
        (Speed::Five, [0, 1, 2, 5]),
        (Speed::Ten, [1, 3, 5, 10]),
        (Speed::Thirty, [5, 10, 15, 30]),
        (Speed::Sixty, [10, 20, 30, 60]),
    ];
    for (speed, seconds) in cases {
        let mut replay = replay(&ids);
        replay.set_speed(speed);
        replay.play();
        for (nanos, offset) in [166_666_667, 166_666_667, 166_666_666, 500_000_000]
            .into_iter()
            .zip(seconds)
        {
            let from = replay.second();
            let to = FIRST + offset;
            assert_eq!(
                moved(replay.tick(Duration::from_nanos(nanos))),
                (to > from).then_some((from, to)),
                "{speed:?} {nanos}"
            );
            assert_eq!(replay.second(), to);
            assert_eq!(replay.view().now(), Some(to));
        }
        assert_eq!(replay.tick(Duration::ZERO), None);
        assert_eq!(replay.second(), FIRST + u64::from(speed.multiplier()));
        assert!(replay.is_playing());
    }
}

#[test]
fn a_pause_ignores_wall_time_and_a_speed_change_preserves_elapsed_fraction() {
    let ids = Registry::default();
    let mut replay = replay(&ids);
    replay.play();
    assert_eq!(replay.tick(Duration::from_millis(300)), None);
    replay.pause();
    assert_eq!(replay.tick(Duration::from_secs(10)), None);
    replay.play();
    assert_eq!(
        moved(replay.tick(Duration::from_millis(700))),
        Some((FIRST, FIRST + 1))
    );
    replay.set_speed(Speed::Two);
    assert_eq!(replay.tick(Duration::from_millis(250)), None);
    replay.set_speed(Speed::Five);
    assert_eq!(
        moved(replay.tick(Duration::from_millis(100))),
        Some((FIRST + 1, FIRST + 2))
    );
}

#[test]
fn a_step_moves_one_grid_second_only_while_paused() {
    let ids = Registry::default();
    let mut replay = replay(&ids);
    assert_eq!(
        (replay.first(), replay.last(), replay.second()),
        (FIRST, LAST, FIRST)
    );
    assert!(!replay.is_playing());
    assert_eq!(replay.step().map(moved), Ok(Some((FIRST, FIRST + 1))));
    replay.play();
    assert_eq!(replay.step(), Err(ReplayError::Playing));
    assert_eq!(replay.second(), FIRST + 1);
    replay.pause();
    assert_eq!(replay.step().map(moved), Ok(Some((FIRST + 1, FIRST + 2))));
}

#[test]
fn seeking_outside_the_day_is_refused_without_changing_the_view() {
    let ids = Registry::default();
    let mut replay = replay(&ids);
    for second in [FIRST - 1, LAST + 1, LAST + 86_400] {
        assert_eq!(
            replay.seek(second),
            Err(ReplayError::OutsideDay {
                second,
                first: FIRST,
                last: LAST
            })
        );
        assert_eq!(replay.second(), FIRST);
        assert_eq!(replay.view().now(), Some(FIRST));
    }
    let move_to_gap = replay.seek(FIRST + 20).unwrap();
    assert_eq!((move_to_gap.from(), move_to_gap.to()), (FIRST, FIRST + 20));
    assert!(replay.view().at(FIRST + 20).is_none());
    assert_eq!(
        replay.view().latest().map(|s| (s.second(), s.age())),
        Some((FIRST + 7, 13))
    );
    replay.play();
    replay.tick(Duration::from_millis(900));
    assert!(replay.seek(LAST + 1).is_err());
    assert!(replay.is_playing());
    assert_eq!(
        moved(replay.tick(Duration::from_millis(100))),
        Some((FIRST + 20, FIRST + 21))
    );
}

#[test]
fn a_backward_seek_is_reported_and_discards_the_old_fraction() {
    let ids = Registry::default();
    let mut replay = replay(&ids);
    replay.seek(FIRST + 100).unwrap();
    replay.play();
    replay.tick(Duration::from_millis(900));
    let backwards = replay.seek(FIRST + 1).unwrap();
    assert!(backwards.backwards());
    assert_eq!((backwards.from(), backwards.to()), (FIRST + 100, FIRST + 1));
    assert_eq!(replay.tick(Duration::from_millis(100)), None);
    assert_eq!(replay.second(), FIRST + 1);
    let same = replay.seek(FIRST + 1).unwrap();
    assert!(!same.backwards());
    assert_eq!(same.from(), same.to());
}

#[test]
fn manual_moves_clear_fraction_and_seeking_the_last_second_pauses() {
    let ids = Registry::default();
    let mut replay = replay(&ids);
    replay.play();
    assert_eq!(replay.tick(Duration::from_millis(900)), None);
    let forward = replay.seek(FIRST + 10).unwrap();
    assert_eq!((forward.from(), forward.to()), (FIRST, FIRST + 10));
    assert!(!forward.backwards());
    assert_eq!(replay.tick(Duration::from_millis(100)), None);
    replay.pause();
    assert_eq!(replay.step().map(moved), Ok(Some((FIRST + 10, FIRST + 11))));
    replay.play();
    assert_eq!(replay.tick(Duration::from_millis(900)), None);
    assert_eq!(
        moved(replay.tick(Duration::from_millis(100))),
        Some((FIRST + 11, FIRST + 12))
    );
    let end = replay.seek(LAST).unwrap();
    assert_eq!((end.from(), end.to()), (FIRST + 12, LAST));
    assert!(!replay.is_playing());
    assert_eq!(replay.view().now(), Some(LAST));
    assert_eq!(replay.tick(Duration::from_secs(1)), None);
    replay.seek(FIRST).unwrap();
    assert!(!replay.is_playing());
    replay.play();
    assert_eq!(replay.tick(Duration::from_millis(999)), None);
    assert_eq!(
        moved(replay.tick(Duration::from_millis(1))),
        Some((FIRST, FIRST + 1))
    );
}

#[test]
fn reaching_the_last_second_pauses_and_never_advances_into_another_day() {
    let ids = Registry::default();
    let mut replay = replay(&ids);
    replay.seek(LAST - 1).unwrap();
    replay.set_speed(Speed::Sixty);
    replay.play();
    assert_eq!(
        moved(replay.tick(Duration::from_secs(2))),
        Some((LAST - 1, LAST))
    );
    assert!(!replay.is_playing());
    replay.play();
    assert!(!replay.is_playing());
    assert_eq!(replay.tick(Duration::from_secs(86_400)), None);
    assert_eq!(replay.step(), Ok(None));
    assert_eq!(replay.view().latest().map(|s| s.second()), Some(LAST));
}

#[test]
fn replay_bounds_cover_all_day_sources_but_each_snapshot_keeps_its_age() {
    use crate::archive::layout::MatrixKind;
    let root = three_roots();
    let sources = Sources {
        archive: root.path().to_path_buf(),
        chain: None,
        matrices: vec![
            MatrixSource {
                kind: MatrixKind::IndexFno,
                symbols: vec!["NIFTY".into()],
                columns: WIRE_ORDER.to_vec(),
            },
            MatrixSource {
                kind: MatrixKind::Stocks,
                symbols: vec!["M&M".into()],
                columns: WIRE_ORDER.to_vec(),
            },
        ],
        day_budget_bytes: 160 * 1024 * 1024,
    };
    let ids = Registry::default();
    let view = View::new(Arc::new(sources.open(date!(2026 - 10 - 29)).unwrap()), &ids);
    let mut replay = Replay::new(view).unwrap();
    let first = 1_793_245_500;
    assert_eq!((replay.first(), replay.last()), (first, first + 6));
    replay.play();
    replay.tick(Duration::from_secs(4));
    assert_eq!(replay.second(), first + 4);
    assert_eq!(
        replay
            .view()
            .matrix_latest(MatrixKind::IndexFno)
            .map(|s| (s.second(), s.age())),
        Some((first + 2, 2))
    );
    assert_eq!(
        replay
            .view()
            .matrix_latest(MatrixKind::Stocks)
            .map(|s| (s.second(), s.age())),
        Some((first + 4, 0))
    );
    assert!(
        replay
            .view()
            .matrix_at(MatrixKind::IndexFno, first + 4)
            .is_none()
    );
}

#[test]
fn a_day_with_no_captured_source_frames_cannot_start_a_replay() {
    let root = three_roots();
    let sources = Sources {
        archive: root.path().to_path_buf(),
        chain: None,
        matrices: Vec::new(),
        day_budget_bytes: 0,
    };
    let ids = Registry::default();
    let view = View::new(Arc::new(sources.open(date!(2026 - 10 - 29)).unwrap()), &ids);
    assert_eq!(
        Replay::new(view).map(|r| r.second()),
        Err(ReplayError::NoFrames)
    );
}
