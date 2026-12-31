use super::*;
use crate::replay::whatif::installed::tests::Ready;
use crate::replay::whatif::whatif_days::ends;
use crate::replay::whatif::whatif_files::strikes;
use crate::replay::whatif::whatif_world::OPENS_AT;
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::whatif::events::Kind;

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

pub(crate) fn draw(
    installed: &Installed,
    setting: &Setting,
    known: Arc<Known>,
) -> Result<Picture, NotKnown> {
    let base = base(installed, (&setting.start, setting.seed), known)?;
    Ok(with_its_line(installed, setting, Arc::new(base)))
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
    let money = (near_the_forward(&picture.known).unwrap() * 100.0) as i64;
    let money = [Of::Call(money), Of::Put(money)];
    let asked = [&[Of::Spot, Of::HeldStraddle], &near[..], &money[..]].concat();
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
    let (straddle, call, put) = (of(Of::HeldStraddle), of(money[0]), of(money[1]));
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
fn a_straddle_s_extremes_are_sums_of_a_call_and_a_put_on_one_path() {
    let ready = Ready::shared();
    let setting = setting(&ready, 1);
    let known = Arc::new(known_at(&ready, 200));
    let picture = draw(&ready.installed, &setting, known).unwrap();
    let on = (&*picture.known, &picture.paths);
    let money = (near_the_forward(&picture.known).unwrap() * 100.0) as i64;
    let each = |of: Of| each_of(&ready.installed, &setting, on, of).unwrap();
    let (calls, puts) = (each(Of::Call(money)), each(Of::Put(money)));
    let asked = [Of::HeldStraddle, Of::Call(money), Of::Put(money)];
    let found = charts(&ready.installed, &setting, &picture, &asked);
    let edges = found
        .into_iter()
        .map(|(_, chart)| chart.unwrap().edges.clone());
    let edges: Vec<Edges> = edges.collect();
    let [straddle, call, put] = &edges[..] else {
        panic!("three charts were asked for");
    };
    for minute in [0, 1, 60, 160] {
        let both = calls.iter().zip(&puts);
        let both = both.map(|(call, put)| call[minute] + put[minute]);
        let mut both: Vec<f32> = both.collect();
        both.sort_by(f32::total_cmp);
        let found = (straddle.lower[minute], straddle.upper[minute]);
        let outside = both.len() / 100;
        let expected = (both[outside - 1], both[both.len() - outside]);
        assert_eq!(found, expected, "{minute}");
        let apart = call.upper[minute] + put.upper[minute];
        assert!(minute == 0 || found.1 < apart, "{minute}");
    }
}

#[test]
fn the_straddle_at_the_money_begins_as_the_held_one_and_changes_its_strike_with_each_path() {
    let ready = Ready::shared();
    let setting = setting(&ready, 1);
    let known = Arc::new(known_at(&ready, 200));
    let picture = draw(&ready.installed, &setting, known).unwrap();
    let on = (&*picture.known, &picture.paths);
    let each = |of: Of| each_of(&ready.installed, &setting, on, of).unwrap();
    let (rolling, held) = (each(Of::AtmStraddle), each(Of::HeldStraddle));
    let last = picture.paths.minutes() - 1;
    let step = strikes()[1] - strikes()[0];
    let far = |path: &usize| {
        let moved = picture.paths.spot(100)[*path] - picture.paths.spot(0)[*path];
        i64::from(moved.abs() as i32) * 100 > 2 * step
    };
    let far: Vec<usize> = (0..picture.paths.count).filter(far).collect();
    assert!(far.len() > 20, "{}", far.len());
    assert!(
        rolling
            .iter()
            .zip(&held)
            .all(|(one, other)| one[0] == other[0])
    );
    assert!(
        far.iter()
            .all(|path| rolling[*path][100] < held[*path][100])
    );
    let whole = |path: &&Vec<f32>| path.iter().all(|value| value.is_finite());
    let whole: Vec<&Vec<f32>> = rolling.iter().filter(whole).collect();
    let fell = whole.iter().filter(|path| path[last] < path[0]).count();
    assert!(whole.len() > 1_900 && fell > whole.len() * 9 / 10, "{fell}");
}

#[test]
fn the_day_s_own_events_are_explained_and_no_other_index_s() {
    let ready = Ready::shared();
    let (_, picture) = drawn(&ready);
    let kinds: Vec<Kind> = picture.explained.iter().map(|one| one.kind).collect();
    assert!(!kinds.contains(&Kind::Budget), "{kinds:?}");
    let policy = picture
        .explained
        .iter()
        .find(|one| one.kind == Kind::Policy);
    let policy = policy.unwrap();
    assert_eq!(policy.at_ts, Some((ends(LATE) + 5 * 60) * 1_000));
    assert_eq!(
        (policy.earlier.days, policy.earlier.without_a_minute),
        (2, 0)
    );
    assert_eq!(policy.quarter_hour.unwrap().days, 2);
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
fn the_futures_gap_along_a_path_is_the_one_its_prices_are_made_with() {
    let ready = Ready::shared();
    let setting = setting(&ready, 1);
    let known = Arc::new(known_at(&ready, 200));
    let picture = draw(&ready.installed, &setting, known).unwrap();
    let on = (&*picture.known, &picture.paths);
    let gaps = each_of(&ready.installed, &setting, on, Of::FuturesGap).unwrap();
    let pricer = pricer(&ready.installed, &setting, on).unwrap();
    for (path, minute) in [(3, 0), (3, 50), (1_200, 100), (1_999, 160)] {
        let spot = pricer.path_at(path, minute).spot;
        let forward = spot * pricer.carried(path, minute);
        let off = f64::from(gaps[path][minute]) - (forward - spot);
        assert!(off.abs() < 0.001, "{path} {minute}: {off}");
    }
    let start = gaps[0][0];
    assert!(gaps.iter().all(|gap| (gap[0] - start).abs() < 0.001));
    let moved = gaps.iter().filter(|gap| (gap[100] - start).abs() > 1.0);
    assert!(moved.count() > 1_000);
}

#[test]
fn a_path_that_trades_without_a_price_ends_no_edge_of_an_option() {
    let ready = Ready::shared();
    let (setting, mut picture) = drawn(&ready);
    let paths = &picture.paths;
    let whole = |of: fn(&Paths, usize) -> &[f32]| -> Vec<f32> {
        let minutes = 0..paths.minutes();
        minutes.flat_map(|at| of(paths, at).to_vec()).collect()
    };
    let mut heights = whole(Paths::height);
    for at in 1..paths.minutes() {
        heights[at * paths.count..][..100].fill(f32::NAN);
    }
    let columns = [whole(Paths::spot), heights, whole(Paths::grown)];
    Arc::get_mut(&mut picture.base).unwrap().paths = Paths::of(paths.from, paths.count, columns);
    let found = charts(
        &ready.installed,
        &setting,
        &picture,
        &[Of::Call(strikes()[24])],
    );
    let chart = found[0].1.clone().unwrap();
    assert_eq!(chart.without, 100 * 15);
    for edge in [&chart.edges.lower, &chart.edges.middle, &chart.edges.upper] {
        assert!(edge.iter().all(|level| level.is_finite()), "{edge:?}");
    }
}

#[test]
fn a_real_price_stands_among_the_paths_on_the_straight_line_between_two_minutes() {
    let ready = Ready::shared();
    let (_, mut picture) = drawn(&ready);
    let nan = f32::NAN;
    let spot = vec![
        100.0, 100.0, 100.0, 100.0, 90.0, 104.0, 110.0, nan, 80.0, 108.0, nan, nan,
    ];
    Arc::get_mut(&mut picture.base).unwrap().paths =
        Paths::of(LATE as usize, 4, [spot.clone(), spot.clone(), spot]);
    let at = |seconds, spot| near(&picture, ends(LATE) + seconds, spot);
    assert_eq!(at(0, 100.0), Some((0, 0)));
    assert_eq!(at(60, 103.0), Some((1, 1)));
    assert_eq!(at(30, 101.6), Some((1, 1)));
    assert_eq!(at(90, 107.0), Some((2, 1)));
    assert_eq!(at(120, 107.0), Some((1, 1)));
    assert_eq!(at(121, 107.0), None, "after the last minute");
    assert_eq!(near(&picture, ends(LATE) - 1, 100.0), None);
}
