use super::*;
use crate::replay::whatif::installed::tests::Ready;
use crate::replay::whatif::shelf::Answer;
use crate::replay::whatif::shelf::tests::Minutes;
use std::time::{Duration, Instant};

const LATE: u64 = 345;
const LONG: Duration = Duration::from_secs(120);

fn at_work(drawer: &Drawer) -> Option<Uuid> {
    drawer.lock().at_work
}

fn next_of(drawer: &Drawer) -> (Uuid, bool) {
    let found = drawer.lock().next();
    let is_a_trace = found.is_some_and(|(_, job)| matches!(job.work, Work::Trace(_)));
    (at_work(drawer).unwrap(), is_a_trace)
}

#[test]
fn the_session_served_longest_ago_goes_first_with_its_newest_minute() {
    let (held, drawer) = (Minutes::new(), Drawer::default());
    let ids = [Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7()];
    let shelves = ids.map(|id| {
        let shelf = Arc::new(Shelf::default());
        held.set(&shelf, 300);
        drawer.add(id, &shelf);
        shelf
    });
    assert_eq!([(); 3].map(|()| next_of(&drawer).0), ids);
    assert!(drawer.is_at_another(ids[0]) && !drawer.is_at_another(ids[2]));
    for (at, shelf) in shelves.iter().enumerate().rev() {
        shelf.reach(shelf_minute(at));
        shelf.hand(held.known(301));
        shelf.hand(held.known(302 + at as u64));
    }
    assert_eq!([(); 3].map(|()| next_of(&drawer).0), ids);
    assert!(drawer.lock().next().is_none());
}

#[test]
fn a_session_that_has_new_work_at_once_waits_until_the_others_have_had_their_turn() {
    let (held, drawer) = (Minutes::new(), Drawer::default());
    let ids = [Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7()];
    let shelves = ids.map(|id| {
        let shelf = Arc::new(Shelf::default());
        held.set(&shelf, 300);
        drawer.add(id, &shelf);
        shelf
    });
    assert_eq!(next_of(&drawer).0, ids[0]);
    shelves[0].reach(shelf_minute(0));
    shelves[0].hand(held.known(302));
    let turns = [(); 3].map(|()| next_of(&drawer).0);
    assert_eq!(turns, [ids[1], ids[2], ids[0]]);
}

fn shelf_minute(at: usize) -> u64 {
    crate::replay::whatif::whatif_world::ends(302 + at as u64)
}

#[test]
fn a_trace_waits_until_no_session_has_a_picture_to_draw() {
    let (held, drawer) = (Minutes::new(), Drawer::default());
    let ids = [Uuid::now_v7(), Uuid::now_v7()];
    let shelves = ids.map(|id| {
        let shelf = Arc::new(Shelf::default());
        held.set(&shelf, 100);
        drawer.add(id, &shelf);
        shelf
    });
    shelves[0].reach(shelf_minute(0));
    shelves[0].hand(held.known(101));
    assert_eq!(next_of(&drawer), (ids[0], false));
    assert_eq!(next_of(&drawer), (ids[1], false));
    assert_eq!(next_of(&drawer), (ids[0], true));
}

#[test]
fn a_session_that_ended_gives_its_place_back_and_a_closed_drawer_ends_its_thread() {
    let (held, drawer) = (Minutes::new(), Arc::new(Drawer::default()));
    let shelf = Arc::new(Shelf::default());
    held.set(&shelf, 300);
    drawer.add(Uuid::now_v7(), &shelf);
    drop(shelf);
    assert!(drawer.lock().next().is_none());
    assert_eq!(drawer.lock().held.len(), 0);
    let (working, installed) = (Arc::clone(&drawer), Arc::clone(&Ready::shared().installed));
    let thread = std::thread::spawn(move || working.work(&installed));
    drawer.close();
    thread.join().unwrap();
}

#[test]
fn a_drawing_that_panics_is_told_and_the_next_one_is_drawn() {
    let ready = Ready::shared();
    let (held, drawer) = (Minutes::new(), Arc::new(Drawer::default()));
    assert_eq!(caught(|| -> u8 { panic!("made to fail") }), None);
    let shelf = Arc::new(Shelf::default());
    let number = held.set(&shelf, 345);
    drawer.add(Uuid::now_v7(), &shelf);
    let (working, installed) = (Arc::clone(&drawer), Arc::clone(&ready.installed));
    let thread = std::thread::spawn(move || working.work(&installed));
    let began = Instant::now();
    let shown = loop {
        match shelf.first_of(number) {
            Answer::Ready(shown) => break shown.unwrap(),
            _ => assert!(began.elapsed() < LONG, "no picture came"),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(shown.version, 1);
    drawer.close();
    thread.join().unwrap();
}

fn first_of(shelf: &Shelf, number: u64) -> crate::replay::whatif::shelf::Shown {
    let began = Instant::now();
    loop {
        match shelf.first_of(number) {
            Answer::Ready(shown) => return shown.unwrap(),
            _ => assert!(began.elapsed() < LONG, "no picture came"),
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn all_who_look_at_one_minute_share_one_drawing_and_another_seed_has_its_own() {
    let ready = Ready::shared();
    let (held, drawer) = (Minutes::new(), Arc::new(Drawer::default()));
    let shelves = [417, 417, 418].map(|seed| {
        let shelf = Arc::new(Shelf::default());
        let number = held.set_with(&shelf, LATE, seed);
        drawer.add(Uuid::now_v7(), &shelf);
        (shelf, number)
    });
    let (working, installed) = (Arc::clone(&drawer), Arc::clone(&ready.installed));
    let thread = std::thread::spawn(move || working.work(&installed));
    let [one, two, other] = shelves
        .each_ref()
        .map(|(shelf, number)| first_of(shelf, *number));
    assert!(Arc::ptr_eq(&one.picture.base, &two.picture.base));
    assert_ne!(one.picture.paths, other.picture.paths);
    let views = [&shelves[0].0, &shelves[1].0].map(|shelf| {
        let Answer::Ready(view) = shelf.view(&[crate::replay::whatif::engine::Of::Spot]) else {
            panic!("the chart in view was drawn with the picture");
        };
        view.charts[0].1.clone().unwrap()
    });
    assert!(Arc::ptr_eq(&views[0], &views[1]));
    drawer.close();
    thread.join().unwrap();
}
