use super::matrix::{expression_sources, name, named_sources, trades_options};
use super::splits::{BEFORE_SPLIT, Splits};
use crate::archive::chain::header::IST;
use crate::archive::matrix::columns::Leg;
use crate::catalogue::object::Reason;
use crate::clock::sources::SourceDays;
use crate::clock::unix_second;
use crate::expr::Source;
use crate::spec::document::{
    BreakoutSource, Document, Entry, EntryTime, FutureSlot, Instrument, StrategyType,
};
use crate::spec::expressions::leg_of;
use time::{Date, OffsetDateTime};

fn slots(document: &Document) -> Vec<Leg> {
    let traded = document.every_leg().filter_map(|leg| match leg.instrument {
        Instrument::Future { slot } => Some(traded_leg(slot)),
        _ => None,
    });
    let broken = match &document.entry {
        Entry::RangeBreakout(rule) => match rule.source {
            BreakoutSource::Future(slot) => Some(traded_leg(slot)),
            _ => None,
        },
        _ => None,
    };
    let mut read = expression_sources(document);
    read.extend(named_sources(document));
    let read = read.into_iter().filter_map(|source| match source {
        Source::Future(slot) => Some(leg_of(slot)),
        _ => None,
    });
    traded.chain(broken).chain(read).collect()
}

fn traded_leg(slot: FutureSlot) -> Leg {
    match slot {
        FutureSlot::Current => Leg::FutCurrent,
        FutureSlot::Mid => Leg::FutMid,
        FutureSlot::Far => Leg::FutFar,
    }
}

fn last_expiry(document: &Document, day: &SourceDays) -> Option<Date> {
    let chain = day.chain().filter(|_| trades_options(document));
    let futures = day.matrices().iter().flat_map(|matrix| {
        let row = matrix.row_of(name(document));
        let expiry = move |leg| {
            let row = row?;
            (0..matrix.len()).find_map(|frame| matrix.expiry(frame, row, leg))
        };
        slots(document).into_iter().filter_map(expiry)
    });
    let options = chain.map(|chain| chain.expiry_date());
    futures.chain(options).max()
}

fn first_decision(document: &Document, date: Date) -> u64 {
    let start = document.session.start.0;
    let entry = match &document.timing.entry {
        EntryTime::At(at) | EntryTime::Between([at, _]) => at.literal().map(|clock| clock.0),
    };
    let first = match document.strategy_type {
        StrategyType::Intraday => entry.map_or(start, |entry| entry.max(start)),
        _ => start,
    };
    unix_second(date, first)
}

fn clock_text(second: u64) -> String {
    let second = i64::try_from(second).unwrap_or_default();
    let at = OffsetDateTime::from_unix_timestamp(second).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    let at = at.to_offset(IST);
    format!("{:02}:{:02}:{:02}", at.hour(), at.minute(), at.second())
}

impl Splits {
    pub fn refuses(&self, document: &Document, day: &SourceDays) -> Option<Reason> {
        let date = day.date();
        let split = self.ahead_of(date)?;
        let refused = |why| Reason::new(BEFORE_SPLIT, None, why).with("first_day", split.first_day);
        if last_expiry(document, day).is_some_and(|expiry| split.first_day <= expiry) {
            return Some(refused(split.on_two_scales()));
        }
        let known = day.share_scale()?.known_late?;
        let first = first_decision(document, date);
        (first < known).then(|| {
            let (told, decides) = (clock_text(known), clock_text(first));
            refused(split.before(&format!(
                "its future traded later than its share, so the scale is known from {told}, after this strategy's first decision at {decides}"
            )))
        })
    }
}
