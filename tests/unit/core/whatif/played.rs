use super::*;
use crate::archive::chain::columns::{Column, WIRE_ORDER};
use crate::archive::support::{Cell as Quote, named, vix_frame, write_day_file};
use crate::candles::support::copied;
use crate::clock::unix_second;
use crate::whatif::held::tests::what_if;
use std::path::Path;
use tempfile::TempDir;
use time::macros::{date, time};

pub(crate) const DATE: Date = date!(2021 - 01 - 06);
const LTP: Column = Column::Price(PriceField::Ltp);
const MILLIS: u64 = 1_000;

pub(crate) fn open_of(date: Date) -> u64 {
    unix_second(date, time!(09:15))
}

pub(crate) struct Written {
    pub root: TempDir,
    pub date: Date,
}

impl Written {
    pub(crate) fn candles(date: Date) -> Self {
        let root = copied(&what_if());
        Self { root, date }
    }

    fn file(&self) -> std::path::PathBuf {
        let (year, date) = (self.date.year(), self.date);
        let file = format!("1MIN/CHAIN/NSE/NIFTY/{year}/{date}.bin.zst");
        self.root.path().join(file)
    }

    pub(crate) fn after(self, second: u64, change: impl Fn(Vec<Vec<u8>>) -> Vec<Vec<u8>>) -> Self {
        let raw = zstd::decode_all(std::fs::File::open(self.file()).unwrap()).unwrap();
        let mut records = Vec::new();
        let mut rest = &raw[..];
        while let Some((length, after)) = rest.split_first_chunk::<4>() {
            let (record, after) = after.split_at(u32::from_le_bytes(*length) as usize);
            records.push(record.to_vec());
            rest = after;
        }
        let stamp = |record: &Vec<u8>| u64::from_le_bytes(record[4..12].try_into().unwrap());
        let header = records.remove(0);
        let ends = |record: &Vec<u8>| stamp(record) / MILLIS + MINUTE;
        let later = records.partition_point(|record| ends(record) <= second);
        let later = records.split_off(later);
        records.extend(change(later));
        let mut raw = Vec::new();
        for record in std::iter::once(&header).chain(&records) {
            raw.extend((record.len() as u32).to_le_bytes());
            raw.extend(record);
        }
        std::fs::write(self.file(), zstd::encode_all(&raw[..], 3).unwrap()).unwrap();
        self
    }

    pub(crate) fn read(&self) -> CandleReplayDay {
        let nifty = named("NIFTY");
        CandleReplayDay::open_index(self.root.path(), nifty, self.date, &[LTP]).unwrap()
    }
}

pub(crate) fn turned_round(later: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let stamps: Vec<[u8; 16]> = later
        .iter()
        .map(|record| record[4..20].try_into().unwrap())
        .collect();
    let others = later.into_iter().rev().zip(stamps);
    others
        .map(|(mut record, stamp)| {
            record[4..20].copy_from_slice(&stamp);
            record
        })
        .collect()
}

pub(crate) type Frames = Vec<(u64, (i64, i64), Vec<(i64, Quote, Quote)>)>;

pub(crate) fn one_strike() -> Vec<(i64, Quote, Quote)> {
    vec![(2_000_000, Quote::default(), Quote::default())]
}

pub(crate) fn by_the_second(day: &CandleReplayDay) -> Frames {
    let mut frames = Frames::new();
    let strikes = day.strikes().to_vec();
    let mut volumes = vec![[0; 2]; strikes.len()];
    for frame in 0..day.len() {
        let (ends, spot) = (day.second(frame), day.spot(frame));
        let vix = day.vix(frame).close().unwrap();
        let mut rows = |at: i64, shares: i64| -> Vec<(i64, Quote, Quote)> {
            let places = strikes.iter().zip(&mut volumes).enumerate();
            let of = places.map(|(place, (strike, volumes))| {
                let [call, put] = [Side::Call, Side::Put].map(|side| {
                    let cell = day.leg(frame, side, place).unwrap();
                    let volume = &mut volumes[side as usize];
                    *volume += cell.volume().unwrap() as i64 / 2 * shares;
                    let ltp = cell.close().unwrap() + at;
                    Quote {
                        ltp,
                        volume: *volume,
                        bid: ltp - 5,
                        ask: ltp + 5,
                        ..Quote::default()
                    }
                });
                (*strike, call, put)
            });
            of.collect()
        };
        let (open, close) = (spot.open().unwrap(), spot.close().unwrap());
        frames.push((ends - MINUTE, (open, vix + 40), rows(35, 1)));
        frames.push((ends - 1, (close, vix), rows(0, 1)));
    }
    frames
}

pub(crate) fn seconds_day(date: Date, expiry: Date, frames: &Frames) -> (TempDir, DayColumns) {
    let root = tempfile::tempdir().unwrap();
    let frames = frames.iter();
    let frames = frames.map(|(second, prices, rows)| vix_frame(second * MILLIS, *prices, rows));
    let frames: Vec<Vec<u8>> = frames.collect();
    let slices: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    let (of, until) = (date.to_string(), expiry.to_string());
    write_day_file(root.path(), "NIFTY", &of, &until, &slices);
    let day = opened(root.path(), date);
    (root, day)
}

fn opened(root: &Path, date: Date) -> DayColumns {
    DayColumns::open(root, named("NIFTY"), date, &WIRE_ORDER).unwrap()
}

fn traded(prices: &Prices) -> usize {
    let every = prices.calls.iter().chain(&prices.puts);
    every.flatten().count()
}

#[test]
fn a_day_of_candles_and_the_same_day_by_the_second_say_the_same_of_every_minute() {
    let candles = Written::candles(DATE).read();
    let (_root, seconds) = seconds_day(DATE, date!(2021 - 01 - 07), &by_the_second(&candles));
    let open = open_of(DATE);
    let told = |day: &dyn PlayedDay| (day.date(), day.expiry(), day.opened(open));
    assert_eq!(told(&candles), told(&seconds));
    assert!(candles.opened(open).is_some());
    let mut untraded = 0;
    for minute in 1..=375 {
        let ends = open + minute * MINUTE;
        assert_eq!(candles.closes(ends), seconds.closes(ends), "{minute}");
        let prices = candles.traded(open, ends).unwrap();
        assert_eq!(
            Some(&prices),
            seconds.traded(open, ends).as_ref(),
            "{minute}"
        );
        untraded += 2 * prices.strikes.len() - traded(&prices);
    }
    assert!(untraded > 500, "{untraded}");
    assert!(candles.closes(open + 5 * MINUTE).vix.is_some());
}

#[test]
fn a_minute_is_known_at_its_end_alone() {
    let candles = Written::candles(DATE).read();
    let open = open_of(DATE);
    for second in [open, open + 30, open + 5 * MINUTE + 59, open + 376 * MINUTE] {
        assert_eq!(candles.closes(second), Closes::default(), "{second}");
        assert_eq!(candles.traded(open, second), None);
    }
}

#[test]
fn after_a_minute_without_a_second_nobody_knows_what_traded_in_the_next() {
    let candles = Written::candles(DATE).read();
    let open = open_of(DATE);
    let mut frames = by_the_second(&candles);
    frames.retain(|(second, ..)| !(open + 600..open + 660).contains(second));
    let (_root, day) = seconds_day(DATE, date!(2021 - 01 - 07), &frames);
    let of = |ends| day.traded(open, ends).map(|prices| traded(&prices));
    assert_eq!(
        (of(open + 660), day.closes(open + 660)),
        (None, Closes::default())
    );
    assert_eq!(of(open + 720), Some(0), "what traded before is not known");
    assert!(day.closes(open + 720).index.is_some());
    assert!(of(open + 780) > Some(15));
}
