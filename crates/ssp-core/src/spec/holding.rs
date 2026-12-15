use super::decimal::whole;
use super::document::{Document, DteBasis, EntryTime, Instrument, StrategyType};
use super::issue::{Code, Issue, Pointer};
use super::json::Json;
use super::read::{Reader, UseKind};
use super::read_filters::MAX_DTE;
use super::values::{Clock, ParamOr};
use time::{Date, Duration, Weekday};

pub fn read(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<StrategyType> {
    match reader.tag(json, path)? {
        "intraday" => {
            reader.object(json, path, &["type"], &[])?;
            Some(StrategyType::Intraday)
        }
        "btst" => {
            let fields = reader.object(json, path, &["type", "exit_next_day_at"], &[])?;
            let exit = reader.field(&fields, "exit_next_day_at", clock);
            Some(StrategyType::Btst {
                exit_next_day_at: exit?,
            })
        }
        "positional" => {
            let fields = reader.object(
                json,
                path,
                &["type", "entry_dte", "exit_dte", "exit_at"],
                &[],
            )?;
            let entry = reader.field(&fields, "entry_dte", dte);
            let exit = reader.field(&fields, "exit_dte", dte);
            let at = reader.field(&fields, "exit_at", clock);
            Some(StrategyType::Positional {
                entry_dte: entry?,
                exit_dte: exit?,
                exit_at: at?,
            })
        }
        other => {
            reader.unknown_tag(path, other, &["intraday", "btst", "positional"], &[]);
            None
        }
    }
}

fn clock(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<Clock>> {
    reader.param_or(json, path, UseKind::Clock, Reader::clock)
}

fn dte(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<i16>> {
    let kind = UseKind::Integer {
        min: 0,
        max: MAX_DTE,
    };
    reader.param_or(json, path, kind, |reader, json, path| {
        let found = match json {
            Json::Number(text) => whole(text)
                .ok()
                .filter(|value| (0..=MAX_DTE).contains(value)),
            _ => None,
        };
        if found.is_none() {
            reader.error(
                Code::Dte,
                path,
                format!("a DTE is a whole number from 0 to {MAX_DTE}"),
            );
        }
        found.and_then(|value| i16::try_from(value).ok())
    })
}

pub fn times(document: &Document, error: &mut impl FnMut(Code, Pointer, &str)) {
    let root = Pointer::root();
    let timing = root.key("timing");
    let holding = root.key("strategy_type");
    let mut entries = Vec::new();
    match &document.timing.entry {
        EntryTime::At(at) => {
            entries.extend(at.literal().map(|at| (timing.key("entry").key("at"), at)));
        }
        EntryTime::Between([start, end]) => {
            let path = timing.key("entry").key("between");
            if let (Some(start), Some(end)) = (start.literal(), end.literal()) {
                if start >= end {
                    error(
                        Code::TimeOrder,
                        path.clone(),
                        "the range's start is not before its end",
                    );
                }
                entries.extend([(path.index(0), start), (path.index(1), end)]);
            }
        }
    }
    let exit = document
        .timing
        .exit_time
        .as_ref()
        .and_then(ParamOr::literal);
    let (own_exit, same_day) = match &document.strategy_type {
        StrategyType::Intraday => {
            if exit.is_none() {
                error(
                    Code::TimeOrder,
                    timing.key("exit_time"),
                    "an intraday strategy needs its exit_time",
                );
            }
            (exit.map(|time| (timing.key("exit_time"), time)), true)
        }
        StrategyType::Btst { exit_next_day_at } => {
            if document.timing.exit_time.is_some() {
                error(
                    Code::TimeOrder,
                    timing.key("exit_time"),
                    "a holding strategy has no intraday exit_time",
                );
            }
            (
                exit_next_day_at
                    .literal()
                    .map(|time| (holding.key("exit_next_day_at"), time)),
                false,
            )
        }
        StrategyType::Positional {
            entry_dte,
            exit_dte,
            exit_at,
        } => {
            if document.timing.exit_time.is_some() {
                error(
                    Code::TimeOrder,
                    timing.key("exit_time"),
                    "a holding strategy has no intraday exit_time",
                );
            }
            let same_day = match (entry_dte.literal(), exit_dte.literal()) {
                (Some(entry), Some(exit)) => {
                    if entry < exit {
                        error(
                            Code::Dte,
                            holding.key("entry_dte"),
                            "entry_dte is not at least exit_dte",
                        );
                    }
                    entry == exit
                }
                _ => false,
            };
            (
                exit_at.literal().map(|time| (holding.key("exit_at"), time)),
                same_day,
            )
        }
    };
    if same_day && let Some((_, exit)) = &own_exit {
        for (path, time) in &entries {
            if time >= exit {
                error(
                    Code::TimeOrder,
                    path.clone(),
                    "the entry is at or after exit_time",
                );
            }
        }
    }
    entries.extend(own_exit);
    if let Some(after) = document
        .timing
        .no_reentry_after
        .as_ref()
        .and_then(ParamOr::literal)
    {
        entries.push((timing.key("no_reentry_after"), after));
    }
    for (path, time) in entries {
        if time < document.session.start || time >= document.session.end {
            error(Code::TimeOrder, path, "the time is outside the session");
        }
    }
}

pub fn warnings(document: &Document, report: &mut impl FnMut(Code, Pointer, &str)) {
    let options = document
        .every_leg()
        .any(|leg| matches!(leg.instrument, Instrument::Option { .. }));
    if !options {
        return;
    }
    let path = Pointer::root().key("strategy_type");
    let reaches_expiry = match &document.strategy_type {
        StrategyType::Intraday => false,
        StrategyType::Btst { .. } => document
            .filters
            .dte
            .as_ref()
            .is_none_or(|days| days.contains(&0)),
        StrategyType::Positional { exit_dte, .. } => exit_dte.literal() == Some(0),
    };
    if reaches_expiry {
        report(
            Code::OneExpiry,
            path,
            "an unclosed option settles at the recorded expiry close; no later expiry is available",
        );
    }
}

const NAMED_AT_MOST: usize = 5;

fn on_weekend(expiry: Date, dte: i64) -> bool {
    let day = expiry - Duration::days(dte);
    matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday)
}

fn listed_dates(dates: &[Date]) -> String {
    let named: Vec<String> = dates
        .iter()
        .take(NAMED_AT_MOST)
        .map(Date::to_string)
        .collect();
    let more = dates.len().saturating_sub(NAMED_AT_MOST);
    match more {
        0 => named.join(", "),
        _ => format!("{} and {more} more", named.join(", ")),
    }
}

pub fn dte_weekends(document: &Document, name: &str, expiries: &[Date]) -> Vec<Issue> {
    let options = document
        .every_leg()
        .any(|leg| matches!(leg.instrument, Instrument::Option { .. }));
    let StrategyType::Positional {
        entry_dte,
        exit_dte,
        ..
    } = &document.strategy_type
    else {
        return Vec::new();
    };
    if !options || document.dte_basis() == DteBasis::Session {
        return Vec::new();
    }
    let path = Pointer::root().key("strategy_type");
    let mut issues = Vec::new();
    for (key, dte) in [("entry_dte", entry_dte), ("exit_dte", exit_dte)] {
        let Some(days) = dte.literal() else {
            continue;
        };
        let falling: Vec<Date> = expiries
            .iter()
            .copied()
            .filter(|expiry| on_weekend(*expiry, i64::from(days)))
            .collect();
        if falling.is_empty() {
            continue;
        }
        let (cycles, verb) = match falling.len() {
            1 => ("that cycle", "has"),
            _ => ("those cycles", "have"),
        };
        let message = format!(
            "in {} of the {} expiries the archive holds for {name} ({}), this DTE falls on a weekend, so {cycles} {verb} no session for it",
            falling.len(),
            expiries.len(),
            listed_dates(&falling)
        );
        issues.push(Issue::new(Code::DteNoSession, &path.key(key), message));
    }
    issues
}
