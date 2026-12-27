use super::tests::{Minutes, line_refused, serve, state};
use super::*;
use crate::replay::whatif::drawer::Drawer;
use crate::replay::whatif::side::WhatIfSide;
use crate::replay::whatif::whatif_days::ends;
use uuid::Uuid;

const FAR: AddedLine = AddedLine::Move { percent: 60.0 };

fn at_work(shelf: &Shelf) -> (Arc<Setting>, Arc<Known>) {
    let Job { setting, work } = shelf.work(false).unwrap();
    let Work::Draw(known, _) = work else {
        panic!("a picture was due");
    };
    (setting, known)
}

fn refused_at(minute: u64) -> Refused {
    Refused {
        reason: "no_smile",
        words: "why".to_string(),
        second: ends(minute),
    }
}

fn named(minute: u64) -> Value {
    json!({"reason": "no_smile", "ts": ends(minute) * 1_000})
}

fn failed(shelf: &Shelf) {
    let (setting, known) = at_work(shelf);
    let why = Err(("few_past_days", "too few".to_string()));
    shelf.drawn((&setting, known.second()), why);
}

fn with_a_line_refused(shelf: &Shelf) {
    let (setting, known) = at_work(shelf);
    let second = known.second();
    shelf.drawn((&setting, second), line_refused(known));
}

fn reason_of(shelf: &Shelf, number: u64) -> &'static str {
    match shelf.first_of(number) {
        Answer::Ready(Err(why)) => why.reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_refused_minute_stays_named_until_a_picture_of_it_or_a_later_one_stands() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    held.set(&shelf, 100);
    serve(&shelf);
    shelf.reach(ends(101));
    shelf.hand(held.known(101));
    let (setting, known) = at_work(&shelf);
    shelf.reach(ends(102));
    shelf.refuse(refused_at(102));
    shelf.drawn((&setting, ends(101)), tests::made(known));
    let now = state(&shelf);
    assert_eq!(now["minute_ts"], json!(ends(101) * 1_000));
    assert_eq!(now["refused"], named(102));
    shelf.reach(ends(103));
    shelf.hand(held.known(103));
    let (setting, known) = at_work(&shelf);
    shelf.reach(ends(104));
    shelf.refuse(refused_at(104));
    let why = Err(("few_past_days", "too few".to_string()));
    shelf.drawn((&setting, known.second()), why);
    assert_eq!(state(&shelf)["refused"], named(104));
    shelf.reach(ends(105));
    shelf.hand(held.known(105));
    serve(&shelf);
    assert_eq!(state(&shelf)["refused"], Value::Null);
}

#[test]
fn a_start_waits_for_its_own_drawing_whatever_minute_is_refused_meanwhile() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    let number = held.set(&shelf, 100);
    shelf.reach(ends(101));
    shelf.refuse(refused_at(101));
    assert!(matches!(shelf.first_of(number), Answer::NotYet));
    let (setting, known) = at_work(&shelf);
    assert!(matches!(shelf.first_of(number), Answer::NotYet));
    shelf.drawn((&setting, ends(100)), tests::made(known));
    assert!(matches!(shelf.first_of(number), Answer::Ready(Ok(_))));
    assert_eq!(state(&shelf)["refused"], named(101));
    let next = held.set_with(&shelf, 101, 9);
    let (setting, _) = at_work(&shelf);
    shelf.reach(ends(102));
    shelf.hand(held.known(102));
    let why = Err(("few_past_days", "too few".to_string()));
    shelf.drawn((&setting, ends(101)), why);
    assert!(matches!(shelf.first_of(next), Answer::NotYet));
    serve(&shelf);
    assert!(matches!(shelf.first_of(next), Answer::Ready(Ok(_))));
}

fn before_and_after(held: &Minutes, shelf: &Shelf, refuse: impl FnOnce(&Shelf) -> u64) -> View {
    held.set(shelf, 100);
    serve(shelf);
    shelf.reach(ends(101));
    shelf.hand(held.known(101));
    serve(shelf);
    let Answer::Ready(before) = shelf.view(&[Of::Spot]) else {
        panic!("the charts in view were drawn");
    };
    assert_eq!(before.ago.len(), 2);
    let number = refuse(shelf);
    assert_ne!(reason_of(shelf, number), "");
    let Answer::Ready(after) = shelf.view(&[Of::Spot]) else {
        panic!("what stood before stands again");
    };
    assert_eq!(after.shown.setting.number, before.shown.setting.number);
    assert!(Arc::ptr_eq(&after.shown.picture, &before.shown.picture));
    assert!(after.shown.version > before.shown.version);
    assert_eq!((&after.first, &after.ago), (&before.first, &before.ago));
    let kept = [&before, &after].map(|view| view.kept.as_ref().unwrap().version);
    assert_eq!(kept, [1, 1]);
    after
}

#[test]
fn a_refused_line_or_seed_gives_back_all_that_stood_before_it() {
    let held = Minutes::new();
    before_and_after(&held, &Shelf::default(), |shelf| {
        let number = held.set_with(shelf, 101, 9);
        with_a_line_refused(shelf);
        number
    });
    before_and_after(&held, &Shelf::default(), |shelf| {
        let number = held.set_with(shelf, 101, 9);
        failed(shelf);
        number
    });
    before_and_after(&held, &Shelf::default(), |shelf| {
        let number = shelf.with_line(Some(FAR)).unwrap();
        with_a_line_refused(shelf);
        number
    });
    let shelf = Shelf::default();
    let after = before_and_after(&held, &shelf, |shelf| {
        let first = held.set_with(shelf, 101, 9);
        let second = held.set_with(shelf, 101, 10);
        assert!(matches!(shelf.first_of(first), Answer::Gone));
        with_a_line_refused(shelf);
        second
    });
    assert!(shelf.work(false).is_none(), "nothing is drawn anew");
    let next = held.set_with(&shelf, 101, 11);
    assert!(next > after.shown.setting.number + 2);
}

#[test]
fn what_was_given_back_goes_on_at_the_minute_that_the_replay_has_reached() {
    let (held, shelf) = (Minutes::new(), Shelf::default());
    let first = held.set(&shelf, 100);
    serve(&shelf);
    let number = held.set_with(&shelf, 100, 9);
    let (setting, known) = at_work(&shelf);
    shelf.reach(ends(101));
    shelf.hand(held.known(101));
    shelf.drawn((&setting, ends(100)), line_refused(known));
    assert!(matches!(shelf.first_of(number), Answer::NotYet));
    with_a_line_refused(&shelf);
    assert_eq!(reason_of(&shelf, number), "line_out_of_reach");
    assert_eq!(state(&shelf)["minute_ts"], json!(ends(100) * 1_000));
    assert_eq!(serve(&shelf), ends(101));
    assert_eq!(shelf.shown().unwrap().setting.number, first);
    held.set_with(&shelf, 101, 9);
    let (setting, known) = at_work(&shelf);
    shelf.rewind(ends(99));
    shelf.hand(held.known(99));
    shelf.drawn((&setting, ends(101)), line_refused(known));
    with_a_line_refused(&shelf);
    assert_eq!(state(&shelf)["minute_ts"], Value::Null);
    assert_eq!(serve(&shelf), ends(99));
    assert_eq!(shelf.first_second(), Some(ends(99)));
    assert_eq!(shelf.shown().unwrap().setting.number, first);
}

#[test]
fn a_minute_is_drawn_again_after_the_replay_went_back_to_the_day_s_start() {
    let (held, shelf) = (Minutes::new(), Arc::new(Shelf::default()));
    let mut side = WhatIfSide::new(Uuid::now_v7(), Some(held.played()), Arc::clone(&shelf));
    let drawer = Arc::new(Drawer::default());
    side.set((held.asked(417), drawer), ends(100)).unwrap();
    serve(&shelf);
    side.go_on(ends(100) + 20, false);
    side.go_on(ends(100) + 10, true);
    assert!(shelf.work(false).is_none(), "the minute stands already");
    for minute in [4, 0] {
        side.go_on(ends(minute) + 30, true);
        let early = json!({"reason": "too_early", "ts": ends(minute) * 1_000});
        let state = state(&shelf);
        assert_eq!(
            (&state["minute_ts"], &state["refused"]),
            (&Value::Null, &early)
        );
        side.go_on(ends(minute) + 31, false);
        assert_eq!(shelf.state(false, Value::Null), state, "said once a minute");
    }
    side.go_on(ends(100), false);
    assert_eq!(serve(&shelf), ends(100));
    let state = state(&shelf);
    assert_eq!(state["minute_ts"], json!(ends(100) * 1_000));
    assert_eq!(state["refused"], Value::Null);
}
