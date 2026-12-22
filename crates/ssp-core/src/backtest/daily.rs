use super::day::DayRun;
use super::input::RunError;
use super::session::traded_underlying;
use crate::candles::daily::{DailySpots, DailyView, Missing};
use crate::expr::{Program, Timeframe};
use crate::spec::document::Document;
use crate::spec::expr_texts::programs;
use crate::tables::HolidayRow;
use crate::view::Holds;
use serde_json::json;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::Date;

const SHORT: &str = "warm_up_short";
const HYBRID: &str = "a daily bar (bar(…, \"1d\")) reads earlier sessions from one source, and a hybrid run has two: run it on candles or per second (SPEC-43)";

pub(super) fn lookback(document: &Document) -> usize {
    let compiled = programs(document);
    let feeds = compiled.iter().flat_map(Program::bar_feeds);
    feeds
        .filter(|feed| feed.timeframe == Timeframe::Day)
        .map(|feed| feed.samples)
        .max()
        .unwrap_or(0)
}

pub fn refused_in_hybrid(document: &Document) -> Option<String> {
    (lookback(document) > 0).then(|| HYBRID.to_string())
}

pub(super) fn daily_spots(
    document: &Document,
    (root, holidays): (&Path, &[HolidayRow]),
    dates: &[Date],
    stop: &AtomicBool,
) -> Result<Option<DailySpots>, RunError> {
    spots_at(document, lookback(document), (root, holidays), dates, stop)
}

pub(super) fn group_spots(
    documents: &[Document],
    earlier: (&Path, &[HolidayRow]),
    dates: &[Date],
    stop: &AtomicBool,
) -> Result<Option<DailySpots>, RunError> {
    let widest = documents.iter().max_by_key(|document| lookback(document));
    match widest {
        Some(document) => spots_at(document, lookback(document), earlier, dates, stop),
        None => Ok(None),
    }
}

fn spots_at(
    document: &Document,
    lookback: usize,
    (root, holidays): (&Path, &[HolidayRow]),
    dates: &[Date],
    stop: &AtomicBool,
) -> Result<Option<DailySpots>, RunError> {
    if lookback == 0 {
        return Ok(None);
    }
    let underlying = traded_underlying(document)?.0;
    let named = (underlying.name(), super::session::exchange(document)?);
    DailySpots::read(root, named, (dates, lookback), holidays, stop)
        .map(Some)
        .ok_or(RunError::Stopped)
}

pub fn seed_day<D: Holds + Clone>(run: &mut DayRun<'_, D>, daily: DailyView<'_>) {
    let earlier = daily.before(run.day.date());
    let open = run.window.open;
    let (_, strategy) = run.warm_view();
    strategy.seed_daily(&earlier.bars);
    if let Some(Missing { date, why }) = earlier.missing {
        let read = earlier.bars.len();
        let detail = json!({
            "days_read": read,
            "short": [{ "track": "bar(spot, \"1d\")", "bars_missing": daily.lookback() - read }],
            "refused": [{ "date": date.to_string(), "why": why }],
        });
        strategy.note(open, SHORT, detail);
    }
}
