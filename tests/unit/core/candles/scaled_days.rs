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

    fn unknown(self) -> Self {
        let empty = self.number(1).put(&[0]);
        (0..11).fold(empty, |bytes, _| bytes.numbers(&[0]))
    }

    fn cells(self, prices: &[i64]) -> Self {
        let zeros = vec![0; prices.len()];
        let flagged = self
            .number(prices.len() as i64)
            .put(&vec![PLAIN_FLAGS; prices.len()]);
        let priced = (0..4).fold(flagged, |bytes, _| bytes.numbers(prices));
        let traded = priced.numbers(&vec![900; prices.len()]);
        let open = traded.numbers(&vec![4_000; prices.len()]);
        (0..5).fold(open, |bytes, _| bytes.numbers(&zeros))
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
    let named = format!("NSE:{symbol}{expiry}FUT");
    let header = started("candles", 2, date)
        .text("FUTURES")
        .text("NSE")
        .text(symbol)
        .text("fyers")
        .number(1);
    let header = instrument(header, (&named, "future", &expiry.to_string()));
    let frames = minutes(date, |minute, frame| match minute < first_minute {
        true => frame.unknown(),
        false => frame.cells(&[price]),
    });
    write(root, &format!("FUTURES/NSE/{symbol}"), date, header, frames);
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
        let header = started("candle-chain", 1, date)
            .text("NSE")
            .text(symbol)
            .text(&expiry.to_string())
            .text("fyers")
            .text(&cash)
            .text("NSE:INDIAVIX-INDEX")
            .number(strike);
        let strikes = [strike - 2_000, strike, strike + 2_000];
        let frames = minutes(date, |_, frame| {
            frame
                .candle(day.cash)
                .candle(1_250)
                .cells(&[premium; 3])
                .numbers(&strikes)
                .cells(&[premium; 3])
        });
        write(root, &format!("CHAIN/NSE/{symbol}"), date, header, frames);
    }
}
