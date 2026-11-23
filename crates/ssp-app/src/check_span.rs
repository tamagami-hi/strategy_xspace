use crate::check::{COMPLETE, REFUSED};
use crate::check_span_book::{BookReport, book_reports};
use crate::cli::SpanArgs;
use crate::register::peak_rss_kib;
use serde::Serialize;
use ssp_core::exchange::Exchange;
use ssp_core::span::elm::ElmDay;
use ssp_core::span::elm::stored::{ElmFile, open};
use ssp_core::span::folder::{Published, SpanDay, SpanFolder};
use ssp_core::span::name::Kind;
use ssp_core::span::refusal::Refused;
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use time::macros::format_description;
use time::{Date, OffsetDateTime, PrimitiveDateTime};

const CONTRACT_ELM: &str = "F_AEL_OPT_CONTRACTS";
const STOCK_ELM: &str = "ael";
const IST: time::UtcOffset = time::macros::offset!(+5:30);

#[derive(Debug, Serialize)]
struct Report {
    span: String,
    version: &'static str,
    date_from: Option<String>,
    date_to: Option<String>,
    kind: Option<&'static str>,
    totals: Totals,
    days: Vec<DayReport>,
    books: Vec<BookReport>,
    elapsed_ms: u128,
    peak_rss_kib: Option<u64>,
}

#[derive(Debug, Default, Serialize)]
struct Totals {
    days: usize,
    partial_days: usize,
    files: usize,
    refused: usize,
    missing: usize,
}

#[derive(Debug, Serialize)]
struct DayReport {
    date: String,
    partial: bool,
    refused: Option<String>,
    missing: Vec<&'static str>,
    files: Vec<FileReport>,
    elm: ElmReport,
}

#[derive(Debug, Serialize)]
struct FileReport {
    file: String,
    kind: &'static str,
    bytes: Option<u64>,
    sha256: String,
    created: Option<String>,
    zipped: String,
    in_force_from: Option<String>,
    underlyings: Option<usize>,
    contracts: Option<usize>,
    read_ms: u128,
    refused: Option<String>,
}

#[derive(Debug, Default, Serialize)]
struct ElmReport {
    files: Vec<String>,
    refused: Option<String>,
}

struct Reading<'a> {
    args: &'a SpanArgs,
    folder: SpanFolder,
    wanted: BTreeSet<String>,
    books: Vec<BookReport>,
}

pub fn run_span(args: &SpanArgs, out: &mut impl Write) -> u8 {
    let started = Instant::now();
    let folder = SpanFolder::new(args.span.clone(), PathBuf::new());
    let dates = match folder.dates(Exchange::Nse) {
        Ok(dates) => dates,
        Err(error) => {
            tracing::error!("check span: {}: {error}", args.span.display());
            return REFUSED;
        }
    };
    let legs = args.legs.iter();
    let mut reading = Reading {
        args,
        folder,
        wanted: legs.map(|leg| leg.underlying.clone()).collect(),
        books: Vec::new(),
    };
    let within = |date: &Date| {
        args.from.is_none_or(|from| *date >= from) && args.to.is_none_or(|to| *date <= to)
    };
    let days: Vec<DayReport> = dates
        .into_iter()
        .filter(within)
        .map(|date| reading.day(date))
        .collect();
    let report = Report {
        span: args.span.display().to_string(),
        version: env!("CARGO_PKG_VERSION"),
        date_from: args.from.map(|date| date.to_string()),
        date_to: args.to.map(|date| date.to_string()),
        kind: args.kind.map(Kind::name),
        totals: totals(&days),
        days,
        books: reading.books,
        elapsed_ms: started.elapsed().as_millis(),
        peak_rss_kib: peak_rss_kib(),
    };
    finish(&report, out)
}

fn finish(report: &Report, out: &mut impl Write) -> u8 {
    if let Err(error) = write_report(report, out) {
        tracing::error!("check span: the report could not be written: {error}");
        return REFUSED;
    }
    let totals = &report.totals;
    let uncharged = report.books.iter().filter(|book| book.refused.is_some());
    let uncharged = uncharged.count();
    tracing::info!(
        "check span: {} days ({} partial), {} files, {} refused, {} missing, {} books, \
         {uncharged} not charged; {} ms",
        totals.days,
        totals.partial_days,
        totals.files,
        totals.refused,
        totals.missing,
        report.books.len(),
        report.elapsed_ms,
    );
    match totals.days > 0 && totals.refused == 0 && uncharged == 0 {
        true => COMPLETE,
        false => REFUSED,
    }
}

fn write_report(report: &Report, out: &mut impl Write) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, report)?;
    writeln!(out)?;
    out.flush()
}

fn totals(days: &[DayReport]) -> Totals {
    let refused = |day: &DayReport| {
        let files = day.files.iter().filter(|file| file.refused.is_some());
        files.count() + usize::from(day.refused.is_some()) + usize::from(day.elm.refused.is_some())
    };
    Totals {
        days: days.len(),
        partial_days: days.iter().filter(|day| day.partial).count(),
        files: days.iter().map(|day| day.files.len()).sum(),
        refused: days.iter().map(refused).sum(),
        missing: days.iter().map(|day| day.missing.len()).sum(),
    }
}

fn minute(moment: PrimitiveDateTime) -> String {
    let format = format_description!("[year]-[month]-[day] [hour]:[minute]");
    moment.format(&format).unwrap_or_default()
}

fn moment(second: u64) -> Option<String> {
    let format = format_description!("[year]-[month]-[day] [hour]:[minute]:[second]");
    let found = OffsetDateTime::from_unix_timestamp(i64::try_from(second).ok()?).ok()?;
    found.to_offset(IST).format(&format).ok()
}

fn size(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().map(|found| found.len())
}

impl Reading<'_> {
    fn day(&mut self, date: Date) -> DayReport {
        match self.folder.day(Exchange::Nse, date) {
            Ok(Some(day)) => self.read(&day),
            Ok(None) => refused(date, "its folder is gone".to_string()),
            Err(file) => refused(date, file.to_string()),
        }
    }

    fn read(&mut self, day: &SpanDay) -> DayReport {
        let (elm, rates) = self.elm(day);
        let chosen = |published: &&Published| {
            let kind = self.args.kind;
            kind.is_none_or(|kind| kind == published.kind())
        };
        let spans: Vec<&Published> = day.spans.iter().filter(chosen).collect();
        DayReport {
            date: day.date.to_string(),
            partial: day.partial,
            refused: None,
            missing: missing(day),
            files: spans
                .into_iter()
                .map(|published| self.file(day.date, published, rates.as_ref()))
                .collect(),
            elm,
        }
    }

    fn elm(&self, day: &SpanDay) -> (ElmReport, Option<ElmDay>) {
        let (contracts, stocks) = (day.contract_elm.as_ref(), day.stock_elm.as_ref());
        let files = [contracts, stocks].into_iter().flatten();
        let files = files.map(ElmFile::name).collect();
        match open(day.date, &self.wanted, contracts, stocks) {
            Ok(rates) => {
                let refused = None;
                (ElmReport { files, refused }, Some(rates))
            }
            Err(file) => {
                let refused = Some(Refused::to_string(&file));
                (ElmReport { files, refused }, None)
            }
        }
    }

    fn file(&mut self, date: Date, published: &Published, rates: Option<&ElmDay>) -> FileReport {
        let started = Instant::now();
        let read = published.stored.parse();
        let read_ms = started.elapsed().as_millis();
        let mut report = FileReport {
            file: published.stored.name.stem(),
            kind: published.kind().name(),
            bytes: size(&published.stored.source),
            sha256: published.stored.sha256.clone(),
            created: None,
            zipped: minute(published.zipped()),
            in_force_from: None,
            underlyings: None,
            contracts: None,
            read_ms,
            refused: None,
        };
        let table = match read {
            Ok(table) => table,
            Err(refusal) => {
                report.refused = Some(refusal.to_string());
                return report;
            }
        };
        let contracts = table.commodities.values().map(|held| held.contracts.len());
        report.contracts = Some(contracts.sum());
        report.underlyings = Some(table.commodities.len());
        report.created = Some(minute(table.created));
        report.in_force_from = moment(published.in_force(table.created));
        let books = book_reports(&report.file, date, &table, &self.args.legs, rates);
        self.books.extend(books);
        report
    }
}

fn missing(day: &SpanDay) -> Vec<&'static str> {
    let held = |kind: Kind| day.spans.iter().any(|published| published.kind() == kind);
    let kinds = Kind::DAY.into_iter().chain([Kind::EndOfDay]);
    let mut missing: Vec<&'static str> =
        kinds.filter(|kind| !held(*kind)).map(Kind::name).collect();
    if day.contract_elm.is_none() {
        missing.push(CONTRACT_ELM);
    }
    if day.stock_elm.is_none() {
        missing.push(STOCK_ELM);
    }
    missing
}

fn refused(date: Date, why: String) -> DayReport {
    DayReport {
        date: date.to_string(),
        partial: false,
        refused: Some(why),
        missing: Vec::new(),
        files: Vec::new(),
        elm: ElmReport::default(),
    }
}
