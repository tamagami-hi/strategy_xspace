use super::*;
use crate::check_whatif_redraw::FORM;
use crate::replay::whatif::installed::tests::{folders, rows};
use crate::replay::whatif::installed::{Installed, NotInstalled};
use crate::replay::whatif::whatif_shares::{DRAWN_BY, TESTED, write_offered, write_shares};
use crate::replay::whatif::whatif_world::{DAY, World, dates_to};
use std::fs;

fn world() -> World {
    let world = World::new();
    let dates = dates_to(DAY);
    write_shares(&world, &dates[..dates.len() - 1]);
    world
}

fn read(world: &World) -> Result<Installed, NotInstalled> {
    Installed::read(&folders(world), &rows())
}

fn names<'a>(movers: &[&'a Mover]) -> Vec<&'a str> {
    movers.iter().map(|mover| mover.name.as_str()).collect()
}

#[test]
fn a_minute_is_asked_about_only_where_its_test_held_and_the_day_s_own_list_names_the_shares() {
    assert_eq!(DRAWN_BY, FORM);
    let world = world();
    let held = read(&world).unwrap().shares.unwrap();
    let movers = held.on(DAY);
    assert_eq!(names(&movers), ["HDFCBANK", "RELIANCE", "ICICIBANK", BANKS]);
    let weights = movers.iter().map(|mover| mover.weight(DAY).unwrap());
    let weights: Vec<i64> = weights.map(|by| (by * 1_000.0).round() as i64).collect();
    assert_eq!(weights, [100, 90, 50, 150]);
    let shuts = |held: &SharesHeld, at: usize, from: usize| held.shuts(held.on(DAY)[at], from);
    assert_eq!(shuts(&held, 0, 280), Some(NOT_TESTED));
    write_offered(&world, [&TESTED, &TESTED[..1]]);
    let held = read(&world).unwrap().shares.unwrap();
    let asked = [269, 270, 285, 300, 301];
    let shares = asked.map(|from| shuts(&held, 0, from));
    let late = Some("too_late");
    assert_eq!(shares, [Some(NOT_TESTED), None, None, None, late]);
    let banks = asked.map(|from| shuts(&held, 3, from));
    let not = Some(NOT_TESTED);
    assert_eq!(
        banks,
        [not, not, not, not, late],
        "beside a start that fails"
    );
}

#[test]
fn a_folder_that_cannot_be_read_asks_nothing_and_leaves_the_rest_of_what_if_standing() {
    let world = World::new();
    assert!(read(&world).unwrap().shares.is_none());
    let whole = self::world();
    fs::write(whole.folder().join("shares/weights.csv"), "date\nx\n").unwrap();
    assert!(read(&whole).unwrap().shares.is_none());
}
