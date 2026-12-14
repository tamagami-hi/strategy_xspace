use crate::backtest::support::sessions;
use crate::clock::unix_second;
use crate::exchange::{Exchange, UnderlyingKind};
use crate::exposure::support::{ms, view_day};
use crate::margin::day::MarginDay;
use crate::margin::position::Position;
use crate::margin::unknown::Unknown;
use crate::margin::walk::{Given, Walked, margin_days};
use crate::results::fills::Side;
use crate::results::support::trade;
use crate::results::trades::{OptionType, Trade};
use crate::results::view::ViewDay;
use crate::span::elm::stored::{contract_file, stock_file};
use crate::span::folder::SpanFolder;
use crate::span::name::{Kind, SpanName};
use crate::span::support::{BEGIN_OF_DAY, CONTRACT_ELM, STOCK_ELM, hex};
use crate::span::table::Contract;
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::{Date, Time};

pub struct Store {
    root: TempDir,
}

fn compact(date: Date) -> String {
    date.to_string().replace('-', "")
}

pub fn of_kind(text: &str, date: Date, kind: Kind, created: &str) -> String {
    let settlement = u8::from(kind.is_settlement());
    text.replace("<date>20261104<", &format!("<date>{}<", compact(date)))
        .replace("<created>202611032225<", &format!("<created>{created}<"))
        .replace("<isSetl>0<", &format!("<isSetl>{settlement}<"))
}

fn zipped(text: &str) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(text.as_bytes()).unwrap();
    encoder.finish().unwrap()
}

impl Store {
    pub fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
        }
    }

    pub fn folder(&self) -> SpanFolder {
        SpanFolder::new(self.published(), self.tables())
    }

    pub fn tables(&self) -> PathBuf {
        self.root.path().join("tables")
    }

    pub fn published(&self) -> PathBuf {
        self.root.path().join("span")
    }

    pub fn day(&self, date: Date) -> PathBuf {
        self.published().join("nse").join(date.to_string())
    }

    pub fn note(&self, date: Date, entry: Value) {
        let manifest = self.day(date).join("manifest.json");
        let mut held: Value = match fs::read(&manifest) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap(),
            Err(_) => json!({ "date": date.to_string(), "missing": [], "files": [] }),
        };
        held["files"].as_array_mut().unwrap().push(entry);
        fs::write(manifest, serde_json::to_vec(&held).unwrap()).unwrap();
    }

    fn file(&self, date: Date, name: &str, bytes: &[u8]) -> String {
        fs::create_dir_all(self.day(date)).unwrap();
        fs::write(self.day(date).join(name), bytes).unwrap();
        hex(bytes)
    }

    pub fn stored(&self, date: Date, kind: Kind, zipped: &str, text: &str) {
        let name = SpanName { date, kind }.to_string();
        let sha256 = self.file(date, &name, &zstd::encode_all(text.as_bytes(), 3).unwrap());
        let entry = json!({ "file": name, "sha256": sha256, "zippedAt": zipped });
        self.note(date, entry);
    }

    pub fn span(&self, date: Date, kind: Kind, created: &str, zipped: &str) {
        self.span_of(date, kind, created, zipped, BEGIN_OF_DAY);
    }

    pub fn span_of(&self, date: Date, kind: Kind, created: &str, zipped: &str, text: &str) {
        let text = of_kind(text, date, kind, created);
        self.stored(date, kind, zipped, &text);
    }

    pub fn contract_elm(&self, date: Date, text: &str) {
        let name = contract_file(date);
        let sha256 = self.file(date, &name, &zipped(text));
        self.note(date, json!({ "file": name, "sha256": sha256 }));
    }

    pub fn stock_elm(&self, date: Date) {
        let name = stock_file(date);
        let (day, month) = (date.day(), &date.month().to_string()[..3]);
        let heading = format!("{day:02}-{month}-{}", date.year());
        let text = STOCK_ELM.replace("04-Nov-2026", &heading);
        let sha256 = self.file(date, &name, text.as_bytes());
        self.note(date, json!({ "file": name, "sha256": sha256 }));
    }

    pub fn whole_day(&self, date: Date) {
        let evening = date.previous_day().unwrap();
        let created = format!("{}2225", compact(evening));
        self.span(
            date,
            Kind::BeginOfDay,
            &created,
            &format!("{evening}T22:26"),
        );
        self.contract_elm(date, CONTRACT_ELM);
        self.stock_elm(date);
    }
}

pub type At = (Date, Time, i64);

pub fn held(id: u32, contract: Contract, quantity: i64, entry: At, exit: Option<At>) -> Trade {
    let (option_type, strike, expiry) = match contract {
        Contract::Future { expiry } => (None, None, expiry),
        Contract::Option {
            expiry,
            side,
            strike,
        } => (Some(side), Some(strike), expiry),
    };
    Trade {
        underlying: "NIFTY".to_string(),
        option_type,
        strike,
        expiry: Some(expiry),
        side: match quantity > 0 {
            true => Side::Buy,
            false => Side::Sell,
        },
        quantity: quantity.abs(),
        entry_date: entry.0,
        entry_ts: ms(entry.0, entry.1),
        entry_price: entry.2,
        exit_ts: exit.map(|(date, time, _)| ms(date, time)),
        exit_price: exit.map(|(.., price)| price),
        entry_fill_id: id * 2,
        exit_fill_id: exit.map(|_| id * 2 + 1),
        ..trade(id)
    }
}

pub fn of_underlying(trade: Trade, symbol: &str) -> Trade {
    Trade {
        underlying: symbol.to_string(),
        ..trade
    }
}

pub fn equity(id: u32, symbol: &str, entry: At, exit: Option<At>) -> Trade {
    let contract = Contract::Future { expiry: entry.0 };
    Trade {
        underlying: symbol.to_string(),
        option_type: None::<OptionType>,
        expiry: None,
        ..held(id, contract, 10, entry, exit)
    }
}

pub fn days(dates: &[Date]) -> Vec<ViewDay> {
    dates.iter().map(|date| view_day(*date, Some(0))).collect()
}

pub const STOCKS: [&str; 2] = ["M&M", "SBIN"];

pub fn kind_of(trades: &[Trade]) -> UnderlyingKind {
    let stock = trades
        .first()
        .is_some_and(|trade| STOCKS.contains(&trade.underlying.as_str()));
    match stock {
        true => UnderlyingKind::Stock,
        false => UnderlyingKind::Index,
    }
}

pub fn exchange_of(trades: &[Trade]) -> Exchange {
    let held = trades
        .first()
        .and_then(|trade| Position::of(trade, kind_of(trades)));
    let found = held.and_then(|position| position.exchange());
    found.unwrap_or(Exchange::Nse)
}

pub fn walked(store: &Store, trades: &[Trade], days: &[ViewDay]) -> Walked {
    let given = Given {
        trades,
        days,
        kind: kind_of(trades),
        exchange: exchange_of(trades),
        sessions: &sessions(),
        holidays: &[],
        folder: &store.folder(),
    };
    margin_days(&given, &mut |_, _| {}, &AtomicBool::new(false)).unwrap()
}

pub fn read_days(store: &Store, trades: &[Trade], days: &[ViewDay]) -> Vec<MarginDay> {
    walked(store, trades, days).days
}

pub fn read_day(store: &Store, trades: &[Trade], date: Date) -> MarginDay {
    let mut read = read_days(store, trades, &days(&[date]));
    assert_eq!(read.len(), 1);
    read.remove(0)
}

pub fn amounts(day: &MarginDay) -> [Option<i64>; 4] {
    [day.span, day.elm, day.premium, day.m_t]
}

pub fn peak(day: &MarginDay, date: Date) -> Time {
    let second = day.peak_second.unwrap();
    let midnight = unix_second(date, Time::MIDNIGHT);
    Time::MIDNIGHT + std::time::Duration::from_secs(second - midnight)
}

pub fn spans(day: &MarginDay) -> Vec<&str> {
    let files = day.files.iter().map(|read| read.file.as_str());
    files.filter(|file| file.starts_with("nsccl")).collect()
}

pub fn reasons(day: &MarginDay) -> Vec<String> {
    day.unknown.iter().map(Unknown::to_string).collect()
}
