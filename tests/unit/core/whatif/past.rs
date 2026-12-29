use super::*;
use crate::candles::chain::ChainFrame;
use crate::whatif::judge::Judged;
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::spot::tests::sessions;
use time::macros::date;

const TRUTH: Truth = Truth::Height {
    fall: 1.4,
    rise: 0.8,
};
const OPENS: u16 = 9 * 60 + 15;
const CLOSES: u16 = 15 * 60 + 30;

pub(crate) struct Read {
    pub held: Held,
    pub day: Day,
    pub frames: Vec<ChainFrame>,
}

pub(crate) fn made(at: usize) -> Read {
    made_on(date!(2023 - 03 - 06), at)
}

pub(crate) fn made_on(from: Date, at: usize) -> Read {
    let held = Held::of(Market::of(TRUTH, weekdays(from, 4)));
    let day = held.market.days()[at];
    let frames = held.market.frames(&day);
    Read { held, day, frames }
}

impl Read {
    pub(crate) fn rows(&self) -> (Vec<PastMinute>, Missed) {
        self.rows_with(|_, _| {})
    }

    fn rows_with(&self, change: impl Fn(u16, &mut Prices)) -> (Vec<PastMinute>, Missed) {
        let closes = |frame: &ChainFrame| frame.timestamp_ms / 1000 + MINUTE;
        let chain = self.frames.iter().map(|frame| {
            let mut prices = Prices::traded(frame);
            change(minute_of(self.day.date, closes(frame)), &mut prices);
            (closes(frame), prices)
        });
        let known = self.held.known();
        let life = Life::of(self.day, known.index, &sessions(), known.rates).unwrap();
        let vix = |second: u64| (second, 12.0 + (second / MINUTE % 7) as f64 / 100.0);
        let closing = (life.hours.open + MINUTE..=life.hours.close).step_by(60);
        let mut missed = Missed::new();
        let held = DayHeld {
            day: &self.day,
            life,
            index: &self.held.market.index(self.day.date),
            vix: &Minutes::made([(life.hours.open, 11.5)], closing.map(vix)),
            chain: &chain.collect(),
        };
        let rows = held.rows(&mut missed);
        (rows, missed)
    }
}

fn at(rows: &[PastMinute], minute: u16) -> &PastMinute {
    &rows[usize::from(minute - OPENS)]
}

#[test]
fn a_day_has_a_row_for_its_open_and_for_the_end_of_each_of_its_minutes() {
    let read = made(0);
    let (rows, _) = read.rows();
    let minutes: Vec<u16> = rows.iter().map(|row| row.minute).collect();
    assert_eq!(minutes, (OPENS..=CLOSES).collect::<Vec<u16>>());
    let first = &rows[0];
    assert_eq!(
        (first.spot_paise, first.vix_x100),
        (Some(2_500_000), Some(1_150))
    );
    assert_eq!((first.smile, first.gap), (None, None));
    let index = read.held.market.index(read.day.date);
    let open = unix_second(read.day.date, time::macros::time!(9:15));
    for row in &rows[1..] {
        let close = index
            .at(open + u64::from(row.minute - OPENS) * MINUTE)
            .unwrap();
        assert_eq!(row.spot_paise, Some((close * 100.0).round() as i64));
        assert_eq!((row.date, row.expiry), (read.day.date, read.day.expiry));
        assert_eq!(row.days_left, 1);
    }
}

#[test]
fn the_smile_stands_at_every_fifth_minute_as_the_measuring_reads_it_and_hangs_on_no_clock() {
    for day in [0, 1] {
        let read = made(day);
        let judged = Judged::read(read.day, &read.frames, &read.held.known()).unwrap();
        let (rows, _) = read.rows();
        let mut smiles = 0;
        for row in &rows {
            let marked = row.minute > OPENS && (row.minute - OPENS).is_multiple_of(MARK_EVERY);
            let second = unix_second(read.day.date, Time::MIDNIGHT) + u64::from(row.minute) * 60;
            let real = judged.cut(second).ok().filter(|_| marked);
            assert_eq!(row.smile.is_some(), real.is_some(), "{}", row.minute);
            let (Some(smile), Some(cut)) = (row.smile, real) else {
                continue;
            };
            smiles += 1;
            let near = |ours: f64, real: f64| (ours / real - 1.0).abs() < 1e-9;
            assert!(near(smile.height_left, cut.height * cut.moment.tau.sqrt()));
            assert!(near(smile.tilt, cut.tilt));
            assert_eq!(smile.bend.is_some(), cut.curve.is_some());
            let bends = smile.bend.zip(cut.curve.map(|curve| curve / cut.height));
            assert!(bends.is_none_or(|(ours, real)| (ours - real).abs() < 1e-9));
        }
        assert!(smiles > 60, "{smiles}");
    }
}

#[test]
fn the_gap_is_the_middle_one_of_its_five_minutes() {
    let read = made(0);
    let lifted = |by: fn(u16) -> f64| {
        let (rows, missed) = read.rows_with(|minute, prices| {
            for (call, put) in prices.calls.iter_mut().zip(&mut prices.puts) {
                *call = call.map(|price| price + by(minute) + 200.0);
                *put = put.map(|price| price + 200.0);
            }
        });
        (at(&rows, 10 * 60).gap, missed)
    };
    let still = lifted(|_| 0.0).0.unwrap();
    let one_wild = lifted(|minute| if minute == 9 * 60 + 57 { 90.0 } else { 0.0 });
    assert!((one_wild.0.unwrap() - still).abs() < 2e-5);
    let most = lifted(|minute| if minute % 5 < 3 { 25.0 } else { 0.0 }).0;
    assert!(
        (most.unwrap() - still - 0.001).abs() < 3e-5,
        "{most:?} {still}"
    );
}

#[test]
fn a_gap_needs_three_strikes_and_three_minutes_and_a_forward_near_the_index() {
    let read = made(0);
    let of = |change: &dyn Fn(u16, &mut Prices)| {
        let (rows, missed) = read.rows_with(change);
        (at(&rows, 10 * 60).clone(), missed)
    };
    let within = |minute: u16, from: u16| (9 * 60 + from..=10 * 60).contains(&minute);
    let two_strikes = |from| {
        move |minute, prices: &mut Prices| {
            let middle = prices.strikes.len() / 2;
            for (at, put) in prices.puts.iter_mut().enumerate() {
                if within(minute, from) && !(middle..middle + 2).contains(&at) && at > middle {
                    *put = None;
                }
            }
            for (at, call) in prices.calls.iter_mut().enumerate() {
                if within(minute, from) && at < middle {
                    *call = None;
                }
            }
        }
    };
    let (row, missed) = of(&two_strikes(59));
    assert!(row.gap.is_some());
    assert_eq!(missed.get("gap_few_strikes"), Some(&2));
    let (row, missed) = of(&two_strikes(58));
    assert_eq!(row.gap, None);
    assert_eq!(missed.get("gap_few_strikes"), Some(&3));
    let (row, missed) = of(&|minute, prices| {
        for call in prices.calls.iter_mut().filter(|_| within(minute, 56)) {
            *call = call.map(|price| price + 800.0);
        }
    });
    assert_eq!(row.gap, None);
    assert_eq!(missed.get("gap_forward_far_from_the_index"), Some(&5));
}

#[test]
fn what_is_unknown_stays_unknown_and_is_counted() {
    let mut read = made(0);
    read.frames.retain(|frame| frame.sequence != 45);
    let (rows, missed) = read.rows();
    let row = at(&rows, OPENS + 45);
    assert_eq!(row.smile, None);
    assert!(row.gap.is_some() && row.spot_paise.is_some());
    assert_eq!(missed.get("smile_no_frame"), Some(&1));
    assert_eq!(missed.get("gap_no_frame"), Some(&1));
}

#[test]
fn while_the_settlement_is_averaged_the_smile_is_read_and_there_is_no_gap() {
    let read = made(1);
    let (rows, missed) = read.rows();
    let half_past_two = at(&rows, 14 * 60 + 30);
    assert!(half_past_two.gap.is_some() && half_past_two.smile.is_some());
    assert!(at(&rows, 15 * 60).gap.is_some());
    let after = &rows[usize::from(15 * 60 + 1 - OPENS)..];
    assert!(after.iter().all(|row| row.gap.is_none()));
    assert!(at(&rows, 15 * 60 + 15).smile.is_some());
    assert!(
        missed.keys().all(|reason| reason.starts_with("smile_")),
        "{missed:?}"
    );
}

#[test]
fn the_minutes_of_the_closing_auction_belong_to_the_day() {
    let read = made_on(date!(2026 - 08 - 03), 0);
    let (rows, _) = read.rows();
    assert_eq!(rows.last().map(|row| row.minute), Some(CLOSES));
    assert!(at(&rows, 15 * 60 + 15).spot_paise.is_some());
}
