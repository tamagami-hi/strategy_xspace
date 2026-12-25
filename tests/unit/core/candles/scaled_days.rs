use crate::clock::unix_second;
use std::path::Path;
use time::Date;
use time::macros::time;

pub const MINUTES: u64 = 375;
const PLAIN_FLAGS: u8 = 7;

#[derive(Debug, Clone, Copy)]
pub struct Scaled {
    pub date: Date,
    pub cash: i64,
    pub future: Option<(Date, i64)>,
    pub chain: Option<(Date, i64, i64)>,
}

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
        self.put(&(text.len() as u64).to_le_bytes())
            .put(text.as_bytes())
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

    fn cells(self, prices: &[i64]) -> Self {
        let known: Vec<Option<i64>> = prices.iter().copied().map(Some).collect();
        self.cells_of(&known)
    }

    fn cells_of(self, prices: &[Option<i64>]) -> Self {
        let flags: Vec<u8> = prices
            .iter()
            .map(|price| price.map_or(0, |_| PLAIN_FLAGS))
            .collect();
        let each = |known: i64| -> Vec<i64> {
            let values = prices.iter().map(|price| price.map_or(0, |_| known));
            values.collect()
        };
        let known: Vec<i64> = prices.iter().map(|price| price.unwrap_or(0)).collect();
        let flagged = self.number(prices.len() as i64).put(&flags);
        let priced = (0..4).fold(flagged, |bytes, _| bytes.numbers(&known));
        let open = priced.numbers(&each(900)).numbers(&each(4_000));
        (0..5).fold(open, |bytes, _| bytes.numbers(&each(0)))
    }

    fn candle(self, price: i64) -> Self {
        let flagged = self.put(&[3]);
        let priced = (0..4).fold(flagged, |bytes, _| bytes.number(price));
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

fn minutes(date: Date, frame: impl Fn(u64, Bytes) -> Bytes) -> Vec<u8> {
    let open = unix_second(date, time!(09:15)) * 1_000;
    let framed = (0..MINUTES).map(|minute| {
        let started = Bytes::tagged(1)
            .number((open + minute * 60_000) as i64)
            .number(minute as i64);
        frame(minute, started).framed()
    });
    framed.flatten().collect()
}

fn write(root: &Path, folder: &str, date: Date, header: Bytes, frames: Vec<u8>) {
    let folder = root.join("1MIN").join(folder).join(date.year().to_string());
    std::fs::create_dir_all(&folder).unwrap();
    let raw = [header.framed(), frames].concat();
    let file = folder.join(format!("{date}.bin.zst"));
    std::fs::write(file, zstd::encode_all(&raw[..], 1).unwrap()).unwrap();
}

fn instrument(header: Bytes, (symbol, kind, expiry): (&str, &str, &str)) -> Bytes {
    header
        .text(symbol)
        .text(kind)
        .text(expiry)
        .number(0)
        .text("")
}

pub fn write_future_from(
    root: &Path,
    symbol: &str,
    (date, expiry, price): (Date, Date, i64),
    first_minute: u64,
) {
    write_futures(root, symbol, date, &[(expiry, price, first_minute)]);
}

pub fn write_futures(root: &Path, symbol: &str, date: Date, futures: &[(Date, i64, u64)]) {
    let header = started("candles", 2, date)
        .text("FUTURES")
        .text("NSE")
        .text(symbol)
        .text("fyers")
        .number(futures.len() as i64);
    let header = futures.iter().fold(header, |header, (expiry, _, _)| {
        let named = format!("NSE:{symbol}{expiry}FUT");
        instrument(header, (&named, "future", &expiry.to_string()))
    });
    let frames = minutes(date, |minute, frame| {
        let priced = futures.iter().map(|(_, price, from)| match minute < *from {
            true => None,
            false => Some(*price),
        });
        frame.cells_of(&priced.collect::<Vec<Option<i64>>>())
    });
    write(root, &format!("FUTURES/NSE/{symbol}"), date, header, frames);
}

pub fn write_chain(
    root: &Path,
    symbol: &str,
    (date, cash): (Date, i64),
    (expiry, strikes, premium): (Date, &[i64], i64),
) {
    let header = started("candle-chain", 1, date)
        .text("NSE")
        .text(symbol)
        .text(&expiry.to_string())
        .text("fyers")
        .text(&format!("NSE:{symbol}-EQ"))
        .text("NSE:INDIAVIX-INDEX")
        .number(strikes[strikes.len() / 2]);
    let premiums = vec![premium; strikes.len()];
    let frames = minutes(date, |_, frame| {
        frame
            .candle(cash)
            .candle(1_250)
            .cells(&premiums)
            .numbers(strikes)
            .cells(&premiums)
    });
    write(root, &format!("CHAIN/NSE/{symbol}"), date, header, frames);
}

pub fn write_day(root: &Path, symbol: &str, day: &Scaled) {
    let date = day.date;
    let cash = format!("NSE:{symbol}-EQ");
    let header = started("candles", 2, date)
        .text("EQUITY")
        .text("NSE")
        .text("")
        .text("fyers")
        .number(1);
    let header = instrument(header, (&cash, "equity", ""));
    let frames = minutes(date, |_, frame| frame.cells(&[day.cash]));
    write(root, "EQUITY/NSE", date, header, frames);
    if let Some((expiry, price)) = day.future {
        write_future_from(root, symbol, (date, expiry, price), 0);
    }
    if let Some((expiry, strike, premium)) = day.chain {
        let strikes = [strike - 2_000, strike, strike + 2_000];
        let chain = (expiry, &strikes[..], premium);
        write_chain(root, symbol, (date, day.cash), chain);
    }
}
