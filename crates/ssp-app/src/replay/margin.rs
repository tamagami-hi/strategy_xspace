use crate::jobs::market_read::NO_SPAN_FILES;
use crate::replay::book_trades::trades_of;
use crate::replay::grid::MILLIS;
use crate::replay::manual::Manual;
use serde_json::{Value, json};
use ssp_core::exchange::{Exchange, UnderlyingKind};
use ssp_core::margin::at::{Asked, MarginAt, margin_at};
use ssp_core::margin::rows::DELIVERY_MARGIN;
use ssp_core::margin::unknown::Unknown;
use ssp_core::margin::walk::MarginError;
use ssp_core::results::trades::Trade;
use ssp_core::span::folder::SpanFolder;
use ssp_core::tables::{HolidayRow, SessionRow};
use std::collections::BTreeSet;
use time::Date;

pub const NO_STRATEGY: Cause = ("no_strategy", "the replay follows no strategy");
pub const UNCONFIGURED: Cause = ("no_span_files", NO_SPAN_FILES);

pub type Cause = (&'static str, &'static str);

pub struct MarginBook {
    pub second: u64,
    pub date: Date,
    pub kind: UnderlyingKind,
    pub exchange: Exchange,
    pub trades: Vec<Trade>,
    pub sessions: Vec<SessionRow>,
    pub holidays: Vec<HolidayRow>,
}

pub enum Booked {
    NoStrategy(u64),
    Book(MarginBook),
}

impl Booked {
    pub fn second(&self) -> u64 {
        match self {
            Self::NoStrategy(second) => *second,
            Self::Book(book) => book.second,
        }
    }
}

pub fn manual_book(manual: &Manual<'_>, second: u64) -> Result<MarginBook, String> {
    let rows = manual.rows();
    let exchange = rows
        .exchange
        .ok_or_else(|| format!("{} has no exchange classified", rows.underlying))?;
    Ok(MarginBook {
        second,
        date: rows.date,
        kind: rows.kind,
        exchange,
        trades: trades_of(&manual.book_at(second), &rows.underlying, rows.date),
        sessions: rows.sessions.clone(),
        holidays: rows.holidays.clone(),
    })
}

pub fn margin_view(
    book: &MarginBook,
    second: u64,
    folder: &SpanFolder,
) -> Result<Value, MarginError> {
    let asked = Asked {
        kind: book.kind,
        trades: &book.trades,
        date: book.date,
        second,
        exchange: book.exchange,
        sessions: &book.sessions,
        holidays: &book.holidays,
        folder,
    };
    margin_at(&asked).map(|margin| view_of(&margin, causes_of(&margin)))
}

pub fn unknown_view(second: u64, (code, words): Cause) -> Value {
    let unread = MarginAt {
        second,
        span: None,
        elm: None,
        premium: None,
        total: None,
        next_second: None,
        files: BTreeSet::new(),
        prior_eod: false,
        partial: false,
        excludes_delivery_margin: false,
        unknown: BTreeSet::new(),
    };
    view_of(&unread, vec![json!({"code": code, "words": words})])
}

fn causes_of(margin: &MarginAt) -> Vec<Value> {
    let cause = |unknown: &Unknown| json!({"code": unknown.code(), "words": unknown.words()});
    margin.unknown.iter().map(cause).collect()
}

fn view_of(margin: &MarginAt, unknown: Vec<Value>) -> Value {
    let files: Vec<&str> = margin.files.iter().map(|read| read.file.as_str()).collect();
    json!({
        "ts": margin.second * MILLIS,
        "margin_paise": margin.total,
        "span_paise": margin.span,
        "elm_paise": margin.elm,
        "premium_paise": margin.premium,
        "next_ts": margin.next_second.map(|second| second * MILLIS),
        "files": files,
        "prior_eod": margin.prior_eod,
        "partial": margin.partial,
        "excludes": margin.excludes_delivery_margin.then_some(DELIVERY_MARGIN),
        "unknown": unknown,
    })
}
