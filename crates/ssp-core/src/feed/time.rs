use super::FeedError;
use crate::archive::chain::header::IST;
use crate::archive::layout::parse_date;
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, Time};

pub fn parse_instant(text: &str) -> Result<u64, FeedError> {
    let bad = || FeedError::BadTime(format!("{text} is not a time"));
    if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
        return text.parse().map_err(|_| bad());
    }
    let moment = match parse_date(text) {
        Some(date) => date.with_time(Time::MIDNIGHT).assume_offset(IST),
        None => OffsetDateTime::parse(text, &Rfc3339).map_err(|_| bad())?,
    };
    u64::try_from(moment.unix_timestamp_nanos() / 1_000_000).map_err(|_| bad())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/time.rs"]
mod tests;
