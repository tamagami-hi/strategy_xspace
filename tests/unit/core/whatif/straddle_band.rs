use super::*;
use crate::archive::chain::columns::{Column, PriceField};
use crate::candles::replay_day::CandleReplayDay;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::cut::Prices;
use crate::whatif::judging::tests::asked;
use crate::whatif::looking::{Asks, LaterDay};
use crate::whatif::paths::Dice;
use crate::whatif::played::Closes;
use crate::whatif::price::tests::play;
use crate::whatif::priced_seen::priced_seen;
use crate::whatif::start::tests::{Held, nifty};
use crate::whatif::whatif_days::LATER;
use crate::whatif::whatif_world::{World, ends_on, rule};
use time::macros::date;

const LTP: Column = Column::Price(PriceField::Ltp);
const LATE: usize = 330;
const CLOSE: usize = 375;

struct WithoutAPut<'a> {
    whole: &'a CandleReplayDay,
    at: u64,
}

impl PlayedDay for WithoutAPut<'_> {
    fn date(&self) -> Date {
        self.whole.date()
    }

    fn expiry(&self) -> Option<Date> {
        PlayedDay::expiry(self.whole)
    }

    fn opened(&self, open: u64) -> Option<f64> {
        self.whole.opened(open)
    }

    fn closes(&self, ends: u64) -> Closes {
        self.whole.closes(ends)
    }

    fn traded(&self, open: u64, ends: u64) -> Option<Prices> {
        let mut prices = self.whole.traded(open, ends)?;
        if ends == self.at {
            prices.puts.iter_mut().for_each(|put| *put = None);
        }
        Some(prices)
    }
}

fn under(version: &str) -> Under {
    Under {
        version: version.to_string(),
        source: "FYERS".to_string(),
        sha256: "5e34".to_string(),
    }
}

fn read(held: &Held, date: Date) -> CandleReplayDay {
    CandleReplayDay::open_index(&held.world.candles(), nifty(), date, &[LTP]).unwrap()
}

fn started(held: &Held, (date, expiry): (Date, Date)) -> Start {
    let later = LaterDay::of(Index::Nifty, date).unwrap();
    held.asked(Asks::ToStartLater(later), (date, expiry))
        .unwrap()
}

#[test]
fn the_straddle_an_hour_on_stands_where_the_prices_of_the_paths_are_judged() {
    for days_left in [0, 1] {
        let play = play(days_left);
        let starts: Vec<usize> = (BAND_FROM..=LATE).step_by(10).collect();
        let found = asked((&play, &play.today), REMEMBERS, &starts, |start| {
            let priced = priced_seen(start).unwrap().unwrap();
            (band_seen(start).unwrap(), priced.stands[0][0])
        });
        let found = found.into_iter().map(|start| start.found.unwrap());
        for (at, (band, judged)) in found.enumerate() {
            assert_eq!(
                (band.date, band.days_left),
                (play.today.day.date, days_left)
            );
            assert_eq!(judged.is_none(), starts[at] + AN_HOUR >= CLOSE);
            assert_eq!(band.found, judged.ok_or(NO_PRICE), "{}", starts[at]);
        }
    }
}

#[test]
fn a_day_with_more_days_left_is_not_asked_at_all() {
    let play = play(2);
    let found = asked((&play, &play.today), REMEMBERS, &[BAND_FROM], |start| {
        (start.known.day().days_left, band_seen(start))
    });
    assert_eq!(found[0].found, Ok((2, None)));
}

#[test]
fn a_new_day_is_one_row_from_a_quarter_to_ten_by_the_picture_of_the_page() {
    let held = Held::of(World::after_the_lock());
    let rules = rule(&[2025, 2026, 2027]);
    for (days_left, day) in [1, 0].into_iter().zip(LATER) {
        let (start, whole) = (started(&held, day), read(&held, day.0));
        let dialled = rules.for_day(day.0).unwrap();
        let of = (Index::Nifty, &dialled as &dyn Dialled);
        let row = band_day(&whole, &start, of, &under("one"));
        assert_eq!((row.date, row.days_left), (day.0, days_left));
        assert_eq!(row.under, under("one"));

        let known = start.known(&whole, ends_on(day.0, 30)).unwrap();
        let dice = Dice {
            seed: u64::from(day.0.to_julian_day().unsigned_abs()) * 4,
            paths: 4_600,
            least_past_days: 100,
        };
        let paths = paths(&known, &start.behind, &dialled, dice).unwrap();
        let pricer = Pricer::new(&known, &start.behind, &paths, &dialled).unwrap();
        let strike = at_the_money(&known).unwrap();
        let [call, put] = [Side::Call, Side::Put].map(|side| Contract { side, strike });
        let [calls, puts] = [call, put].map(|leg| pricer.contract(leg).values);
        let real = whole.traded(0, ends_on(day.0, 90)).unwrap();
        let real = [call, put].map(|leg| real.price(leg.side, strike).unwrap());
        let on_a_path = |path: usize| f64::from(calls[60 * 4_600 + path] + puts[60 * 4_600 + path]);
        let below = |by: f64| {
            let paths = (0..4_600).filter(|path| on_a_path(*path) < real.iter().sum::<f64>() + by);
            paths.count()
        };
        let stands = row.found.unwrap();
        assert_eq!((stands.alike, stands.of), (0, 4_600));
        let near = below(-0.05)..=below(0.05);
        assert!(near.contains(&stands.under), "{stands:?} beside {near:?}");
    }
}

#[test]
fn a_day_without_a_price_or_with_more_days_left_keeps_its_reason() {
    let held = Held::of(World::after_the_lock());
    let rules = rule(&[2026]);
    let dialled = rules.for_day(LATER[0].0).unwrap();
    let of = (Index::Nifty, &dialled as &dyn Dialled);
    let (start, whole) = (started(&held, LATER[0]), read(&held, LATER[0].0));
    let without = |minute: u64| {
        let day = WithoutAPut {
            whole: &whole,
            at: ends_on(LATER[0].0, minute),
        };
        band_day(&day, &start, of, &under("one")).found
    };
    assert_eq!(without(90), Err(NO_PRICE.to_string()));
    assert!(without(89).is_ok() && without(91).is_ok());
    assert!(without(30).is_err());
    let (start, whole) = (started(&held, LATER[2]), read(&held, LATER[2].0));
    let far = band_day(&whole, &start, of, &under("one"));
    assert!(far.days_left > 1);
    assert_eq!(far.found, Err(MORE_DAYS_LEFT.to_string()));
}

#[test]
fn the_band_leaves_out_five_of_a_hundred_paths_on_either_side() {
    let at = |under: usize| Stands {
        under,
        alike: 0,
        of: 2_000,
    };
    assert_eq!([99, 100].map(|under| is_inside(at(under))), [false, true]);
    assert_eq!(
        [1_900, 1_901].map(|under| is_inside(at(under))),
        [true, false]
    );
}

#[test]
fn the_line_stands_at_thirteen_of_the_last_twenty_and_never_before_there_are_twenty() {
    let days = |outside: usize, inside: usize| [vec![false; outside], vec![true; inside]].concat();
    let last = LastDays::of(&days(7, 13));
    assert_eq!((last.counted, last.inside, last.warns()), (20, 13, true));
    let last = LastDays::of(&days(6, 14));
    assert_eq!((last.counted, last.inside, last.warns()), (20, 14, false));
    let last = LastDays::of(&days(19, 0));
    assert_eq!((last.counted, last.inside, last.warns()), (19, 0, false));
    let last = LastDays::of(&days(8, 13));
    assert_eq!((last.counted, last.inside, last.warns()), (20, 13, true));
    let last = LastDays::of(&days(50, 20));
    assert_eq!((last.counted, last.inside, last.warns()), (20, 20, false));
    assert_eq!(LastDays::of(&[]), LastDays::default());
}

#[test]
fn each_counted_day_tells_the_twenty_up_to_it_under_its_own_version() {
    let row = |day: u8, version: &str, found: Result<usize, &str>| BandDay {
        date: date!(2027 - 01 - 01).replace_day(day).unwrap(),
        days_left: 0,
        under: under(version),
        found: found.map_err(str::to_string).map(|under| Stands {
            under,
            alike: 0,
            of: 2_000,
        }),
    };
    let mut rows = vec![
        row(4, "one", Ok(1_000)),
        row(2, "one", Err(NO_PRICE)),
        row(1, "one", Ok(3)),
        row(1, "two", Ok(1_000)),
        row(3, "one", Ok(1_999)),
    ];
    let told = |rows: &[BandDay], version: &str| -> Vec<(u8, usize, usize)> {
        let each = after_each_day(rows, version).into_iter();
        each.map(|(day, last)| (day.day(), last.counted, last.inside))
            .collect()
    };
    assert_eq!(told(&rows, "one"), [(1, 1, 0), (3, 2, 0), (4, 3, 1)]);
    assert_eq!(told(&rows, "two"), [(1, 1, 1)]);
    assert!(told(&rows, "three").is_empty());
    rows.extend((5..=24).map(|day| row(day, "one", Ok(1_000))));
    let last = told(&rows, "one").last().copied();
    assert_eq!(last, Some((24, 20, 20)));
}
