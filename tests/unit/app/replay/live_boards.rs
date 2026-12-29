use super::*;
use crate::live::settings::LiveSetup;
use crate::replay::whatif::installed::tests::Ready;
use crate::replay::whatif::live_world::{ends, nifty, recorded};
use crate::replay::whatif::whatif_days::RUNNING as DAY;
use serde_json::json;

fn board(date: Date) -> Arc<Board> {
    let live = Arc::new(Live::of(&LiveSetup::from_lookup(|_| None), None));
    let hours = Hours {
        open: ends(0),
        close: ends(360),
    };
    Arc::new(Board::new(live, (nifty(), date), hours))
}

#[test]
fn each_later_picture_takes_the_place_of_the_one_before_and_outlives_the_app() {
    let ready = Ready::following();
    let days = recorded(&ready.world.archive());
    let data = tempfile::tempdir().unwrap();
    let boards = Boards::reading(Some(data.path()));
    assert!(boards.snapshots().is_empty());
    let board = board(DAY);
    for (minute, stands) in [(40, 40), (42, 42), (41, 42)] {
        boards.drawn(&board, &days[minute - 1], ends(minute as u64));
        let snapshot = boards.snapshot(nifty(), DAY).unwrap();
        assert_eq!((snapshot.first, snapshot.last), (ends(40), ends(stands)));
    }
    let again = Boards::reading(Some(data.path()));
    assert_eq!(again.snapshots(), boards.snapshots());
    assert_eq!(again.snapshots()[0]["minute_ts"], json!(ends(42) * 1_000));
    assert!(again.snapshot(nifty(), DAY.next_day().unwrap()).is_none());
}

#[test]
fn what_the_comparison_found_is_kept_with_the_record_that_it_was_made_for() {
    let ready = Ready::following();
    let days = recorded(&ready.world.archive());
    let data = tempfile::tempdir().unwrap();
    let boards = Boards::reading(Some(data.path()));
    let board = board(DAY);
    boards.drawn(&board, &days[39], ends(40));
    let record = boards.not_compared().pop().unwrap();
    let whole = days.last().unwrap();
    let found = record.compared_with(whole, None);
    boards.drawn(&board, &days[40], ends(41));
    boards.compared(&record, found);
    let newer = boards.not_compared().pop().unwrap();
    assert_eq!(
        newer.last,
        ends(41),
        "a newer picture is not the one compared"
    );
    let found = newer.compared_with(whole, None);
    boards.compared(&newer, found);
    assert!(boards.not_compared().is_empty());
    let told = json!({"minutes_compared": 41, "minutes_differ": 0, "prices": found.prices});
    let again = Boards::reading(Some(data.path()));
    assert_eq!(again.snapshots()[0]["archive"], told);
    assert!(again.not_compared().is_empty());
}
