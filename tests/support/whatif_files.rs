use super::whatif_world::{DAY, EXPIRY, MINUTE, OPENS_AT, VIX, ends_on, open_of};
use ssp_core::archive::chain::columns::Side;
use ssp_core::clock::unix_second;
use ssp_core::greeks::black76;
use std::path::Path;
use time::Date;
use time::macros::time;

const STRIKES: i64 = 24;
const STRIKE_STEP: i64 = 5_000;
const RATE: f64 = 0.06;
const YEAR: f64 = 365.0 * 86_400.0;
const EVERY_CELL: u8 = 7;
const PRESENT: u8 = 3;
const COLUMNS: usize = 15;
const WITH_IV_AND_DELTA: u8 = EVERY_CELL | 8 | 16;
pub const NOT_TRADED: i64 = 0;

struct Bytes(Vec<u8>);

impl Bytes {
    fn tagged(tag: u32) -> Self {
        Self(tag.to_le_bytes().to_vec())
    }

    fn put(mut self, bytes: &[u8]) -> Self {
        self.0.extend(bytes);
        self
    }

    fn text(self, text: &str) -> Self {
        self.number(text.len() as i64).put(text.as_bytes())
    }

    fn number(self, value: i64) -> Self {
        self.put(&value.to_le_bytes())
    }

    fn numbers(self, values: &[i64]) -> Self {
        let counted = self.number(values.len() as i64);
        values
            .iter()
            .fold(counted, |bytes, value| bytes.number(*value))
    }

    fn cells(self, opens: &[i64], closes: &[i64]) -> Self {
        self.cells_with(opens, closes, None)
    }

    fn cells_with(self, opens: &[i64], closes: &[i64], saved: Option<[f64; 2]>) -> Self {
        let both = |of: fn(i64, i64) -> i64| -> Vec<i64> {
            let two = opens.iter().zip(closes);
            two.map(|(open, close)| of(*open, *close)).collect()
        };
        let where_traded = |value: i64| -> Vec<i64> {
            let traded = closes.iter().map(|close| *close != NOT_TRADED);
            traded
                .map(|traded| if traded { value } else { 0 })
                .collect()
        };
        let flag = saved.map_or(EVERY_CELL, |_| WITH_IV_AND_DELTA);
        let flags = where_traded(flag.into()).into_iter();
        let flags: Vec<u8> = flags.map(|flag| flag as u8).collect();
        let priced = self
            .number(closes.len() as i64)
            .put(&flags)
            .numbers(opens)
            .numbers(&both(i64::max))
            .numbers(&both(i64::min))
            .numbers(closes);
        let traded = priced
            .numbers(&where_traded(900))
            .numbers(&where_traded(4_000));
        let [iv, delta] = saved
            .unwrap_or_default()
            .map(|value| value.to_bits() as i64);
        let greeks = [iv, delta, 0, 0, 0].into_iter();
        greeks.fold(traded, |bytes, greek| bytes.numbers(&where_traded(greek)))
    }

    fn candle(self, open: i64, close: i64) -> Self {
        let priced = [open, open.max(close), open.min(close), close];
        let priced = priced.into_iter().fold(self.put(&[PRESENT]), Self::number);
        priced.number(900)
    }

    fn framed(self) -> Vec<u8> {
        [&(self.0.len() as u32).to_le_bytes()[..], &self.0].concat()
    }
}

fn started(schema: &str, version: u32, date: Date) -> Bytes {
    Bytes::tagged(0)
        .put(&version.to_le_bytes())
        .text(schema)
        .text("1MIN")
        .text(&date.to_string())
}

fn write(folder: &Path, date: Date, header: Bytes, frames: impl Iterator<Item = Bytes>) {
    std::fs::create_dir_all(folder).unwrap();
    let frames = frames.flat_map(Bytes::framed);
    let raw: Vec<u8> = header.framed().into_iter().chain(frames).collect();
    let packed = zstd::encode_all(&raw[..], 1).unwrap();
    std::fs::write(folder.join(format!("{date}.bin.zst")), packed).unwrap();
}

fn frame_of(date: Date, minute: usize) -> Bytes {
    let starts = (open_of(date) + minute as u64 * MINUTE) * 1_000;
    Bytes::tagged(1).number(starts as i64).number(minute as i64)
}

pub fn write_index(root: &Path, (name, symbol): (&str, &str), date: Date, levels: &[i64]) {
    let header = started("candles", 2, date)
        .text("INDEX")
        .text("NSE")
        .text(name)
        .text("fyers")
        .number(1)
        .text(symbol)
        .text("index")
        .text("")
        .number(0)
        .text("");
    let frames = levels.windows(2).enumerate();
    let frames = frames.map(|(minute, two)| frame_of(date, minute).cells(&two[..1], &two[1..]));
    let folder = format!("1MIN/INDEX/NSE/{name}/{}", date.year());
    write(&root.join(folder), date, header, frames);
}

pub fn strikes() -> Vec<i64> {
    let steps = -STRIKES..=STRIKES;
    steps.map(|at| OPENS_AT + at * STRIKE_STEP).collect()
}

fn premium(expiry: Date, side: Side, (level, strike): (i64, i64), second: u64) -> i64 {
    let (index, strike) = (level as f64 / 100.0, strike as f64 / 100.0);
    let years = (unix_second(expiry, time!(15:40)) - second) as f64 / YEAR;
    let sigma = 0.13 - 0.4 * (strike / index).ln();
    let price = match (years > 0.0, side) {
        (true, _) => {
            black76(side, index, strike, years, RATE, sigma)
                .unwrap()
                .price
        }
        (false, Side::Call) => (index - strike).max(0.0),
        (false, Side::Put) => (strike - index).max(0.0),
    };
    ((price * 20.0).round() as i64 * 5).max(5)
}

fn premiums(expiry: Date, side: Side, level: i64, second: u64) -> Vec<i64> {
    let priced = strikes().into_iter();
    priced
        .map(|strike| premium(expiry, side, (level, strike), second))
        .collect()
}

pub struct Made<'a> {
    pub levels: &'a [i64],
    pub vix: fn(usize) -> i64,
    pub saved: Option<[f64; 2]>,
    pub closes: &'a [(Side, i64, i64)],
    pub ahead: i64,
}

impl<'a> Made<'a> {
    pub fn of(levels: &'a [i64]) -> Self {
        Self {
            levels,
            vix: |_| VIX,
            saved: None,
            closes: &[],
            ahead: 0,
        }
    }

    pub fn write_chain(&self, candles: &Path) {
        self.write_chain_of((DAY, EXPIRY), candles);
    }

    pub fn write_chain_of(&self, (date, expiry): (Date, Date), candles: &Path) {
        let header = started("candle-chain", 1, date)
            .text("NSE")
            .text("NIFTY")
            .text(&expiry.to_string())
            .text("fyers")
            .text("NSE:NIFTY50-INDEX")
            .text("NSE:INDIAVIX-INDEX")
            .number(OPENS_AT);
        let frames = self.levels.windows(2).enumerate().map(|(minute, two)| {
            let of = |side| {
                let mut closes = premiums(
                    expiry,
                    side,
                    two[1] + self.ahead,
                    ends_on(date, minute as u64 + 1),
                );
                for (_, strike, close) in self.closes.iter().filter(|own| own.0 == side) {
                    closes[strikes().binary_search(strike).unwrap()] = *close;
                }
                closes
            };
            let (calls, puts) = (of(Side::Call), of(Side::Put));
            frame_of(date, minute)
                .candle(two[0], two[1])
                .candle((self.vix)(minute), (self.vix)(minute + 1))
                .cells_with(&calls, &calls, self.saved)
                .numbers(&strikes())
                .cells_with(&puts, &puts, self.saved)
        });
        let folder = format!("1MIN/CHAIN/NSE/NIFTY/{}", date.year());
        write(&candles.join(folder), date, header, frames);
    }

    pub fn write_seconds(&self, archive: &Path) {
        self.write_seconds_of((DAY, EXPIRY), archive);
    }

    pub fn write_seconds_of(&self, (date, expiry): (Date, Date), archive: &Path) {
        let header = Bytes::tagged(0)
            .put(&2_u32.to_le_bytes())
            .text(&date.to_string())
            .text("NIFTY")
            .text(&expiry.to_string())
            .put(&RATE.to_le_bytes());
        let frames = self.levels.windows(2).enumerate();
        let frames = frames.flat_map(|(minute, two)| {
            let closes = ends_on(date, minute as u64 + 1);
            let volume = 10 * (minute as i64 + 1);
            let (began, ended) = ((self.vix)(minute), (self.vix)(minute + 1));
            let within = [
                (closes - 60, two[0], began),
                (closes - 30, two[0] + 700, began),
                (closes - 1, two[1], ended),
            ];
            within.map(|at| wire((expiry, self.ahead), at, closes, volume))
        });
        write(&archive.join("INDICES/NIFTY"), date, header, frames);
    }
}

pub fn write_chain(candles: &Path, levels: &[i64]) {
    Made::of(levels).write_chain(candles);
}

fn wire(
    (expiry, ahead): (Date, i64),
    (second, level, vix): (u64, i64, i64),
    closes: u64,
    volume: i64,
) -> Bytes {
    let wide = strikes().len();
    let side = |bytes: Bytes, side: Side| {
        let premiums = premiums(expiry, side, level + ahead, closes);
        (0..COLUMNS).fold(bytes, |bytes, column| match column {
            0 | 5 | 7 => bytes.numbers(&premiums),
            2 => bytes.numbers(&vec![volume; wide]),
            _ => bytes.numbers(&vec![1; wide]),
        })
    };
    let started = Bytes::tagged(1)
        .number(second as i64 * 1_000)
        .number(0)
        .number(level)
        .number(vix);
    side(side(started, Side::Call).numbers(&strikes()), Side::Put)
}
