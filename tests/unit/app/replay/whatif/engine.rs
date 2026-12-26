use super::*;
use crate::replay::whatif::installed::tests::Ready;
use crate::replay::whatif::whatif_files::strikes;
use crate::replay::whatif::whatif_world::{OPENS_AT, ends};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::replay_day::CandleReplayDay;

pub(crate) const LATE: u64 = 345;

pub(crate) fn known_at(ready: &Ready, minute: u64) -> Known {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    let candles = ready.world.candles();
    let date = ready.start().day.date;
    let day = CandleReplayDay::open_index(&candles, nifty, date, &ltp).unwrap();
    ready.start().known(&day, ends(minute)).unwrap()
}

pub(crate) fn setting(ready: &Ready, number: u64) -> Arc<Setting> {
    Arc::new(Setting {
        number,
        seed: 417,
        line: None,
        start: ready.start(),
    })
}

fn drawn(ready: &Ready) -> (Arc<Setting>, Picture) {
    let setting = setting(ready, 1);
    let known = Arc::new(known_at(ready, LATE));
    let picture = draw(&ready.installed, &setting, known).unwrap();
    (setting, picture)
}

#[test]
fn a_picture_holds_two_thousand_paths_and_its_charts_are_read_along_the_same_three() {
    let ready = Ready::shared();
    let (setting, picture) = drawn(&ready);
    assert_eq!((picture.paths.count, picture.paths.minutes()), (2_000, 16));
    assert!(picture.alike.unwrap() > 100);
    let strike = strikes()[24];
    assert_eq!(strike, OPENS_AT);
    let near = [Of::Call(strike), Of::Put(strike)];
    let money = (at_the_money(&picture.known).unwrap() * 100.0) as i64;
    let money = [Of::Call(money), Of::Put(money)];
    let asked = [&[Of::Spot, Of::AtmStraddle], &near[..], &money[..]].concat();
    let found = charts(&ready.installed, &setting, &picture, &asked);
    let order: Vec<Of> = found.iter().map(|(of, _)| *of).collect();
    assert_eq!(order, asked);
    let of = |of: Of| {
        found
            .iter()
            .find(|(each, _)| *each == of)
            .unwrap()
            .1
            .clone()
            .unwrap()
    };
    let spot = of(Of::Spot);
    let along = picture.lines.map(|path| picture.paths.spots().path(path));
    assert_eq!((&spot.lines, &spot.edges), (&along, &picture.edges));
    let (straddle, call, put) = (of(Of::AtmStraddle), of(money[0]), of(money[1]));
    for line in 0..LINES {
        let two = call.lines[line].iter().zip(&put.lines[line]);
        let sum: Vec<f32> = two.map(|(call, put)| call + put).collect();
        assert_eq!(straddle.lines[line], sum);
    }
    for row in 0..16 {
        let counted: u16 = straddle.grid.counts[row].iter().sum();
        let beyond: u16 = straddle.grid.beyond[row].iter().sum();
        assert_eq!(counted + beyond, 2_000, "{row}");
    }
}

#[test]
fn the_same_dice_draw_the_same_picture_and_an_hour_on_is_read_from_its_edges() {
    let ready = Ready::shared();
    let (setting, picture) = drawn(&ready);
    let again = draw(&ready.installed, &setting, picture.known.clone()).unwrap();
    assert_eq!(again.paths, picture.paths);
    assert_eq!(an_hour_on(&picture.edges), None);
    let earlier = known_at(&ready, 290);
    let hour = trace(&ready.installed, &setting, &earlier).unwrap();
    let whole = draw(&ready.installed, &setting, Arc::new(earlier)).unwrap();
    assert_eq!(hour, [whole.edges.lower[60], whole.edges.upper[60]]);
}

#[test]
fn a_real_price_stands_among_the_paths_on_the_straight_line_between_two_minutes() {
    let ready = Ready::shared();
    let (_, mut picture) = drawn(&ready);
    let nan = f32::NAN;
    let spot = vec![
        100.0, 100.0, 100.0, 100.0, 90.0, 104.0, 110.0, nan, 80.0, 108.0, nan, nan,
    ];
    picture.paths = Paths::of(LATE as usize, 4, [spot.clone(), spot.clone(), spot]);
    let at = |seconds, spot| near(&picture, ends(LATE) + seconds, spot);
    assert_eq!(at(0, 100.0), Some((0, 0)));
    assert_eq!(at(60, 103.0), Some((1, 1)));
    assert_eq!(at(30, 101.6), Some((1, 1)));
    assert_eq!(at(90, 107.0), Some((2, 1)));
    assert_eq!(at(120, 107.0), Some((1, 1)));
    assert_eq!(at(121, 107.0), None, "after the last minute");
    assert_eq!(near(&picture, ends(LATE) - 1, 100.0), None);
}
