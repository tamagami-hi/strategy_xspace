use crate::candles::chain::ChainFrame;
use crate::candles::names::Segment;
use crate::whatif::days::{Index, READ_FOR_STUDY};
use crate::whatif::errors::{DayErrors, Dialled, KEEPS, MOVES, Row, SIMPLE, errors_at};
use crate::whatif::form::After;
use crate::whatif::how_many::{dice_at, seed_of_day};
use crate::whatif::judge::NoDay;
use crate::whatif::judging::every_start;
use crate::whatif::known::NotKnown;
use crate::whatif::lock::{place_on, sha256_hex};
use crate::whatif::luck::Stands;
use crate::whatif::paths::paths;
use crate::whatif::played::PlayedDay;
use crate::whatif::real_way::{RealWay, moves};
use crate::whatif::seen::ENDS;
use crate::whatif::spot::MINUTE;
use crate::whatif::start::Start;
use std::io::Error;
use std::path::Path;
use time::Date;
use time::macros::date;

pub const WATCHED_FROM: Date = date!(2026 - 09 - 01);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Missed {
    pub options: u32,
    pub moves: f64,
    pub keeps: f64,
    pub rule: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub missed: [Option<Missed>; After::MARKED.len()],
    pub ends: [Option<Stands>; ENDS.len()],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Under {
    pub version: String,
    pub source: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Watched {
    pub date: Date,
    pub start: u16,
    pub days_left: u16,
    pub under: Under,
    pub found: Result<Found, String>,
}

pub fn is_watched(date: Date) -> bool {
    date >= WATCHED_FROM && !READ_FOR_STUDY.contains(&date)
}

pub fn chain_sha256(candles: &Path, index: Index, date: Date) -> Result<String, Error> {
    let place = place_on(date, Segment::Chain, index);
    let bytes = std::fs::read(candles.join(place.relative()))?;
    Ok(sha256_hex(&bytes))
}

fn missed(day: &DayErrors, after: After) -> Option<Missed> {
    let wanted = |row: &Row| row.key.after == after && row.is_judged() && !row.settled;
    let rows = day.rows.iter().filter(|row| wanted(row));
    let options = rows.map(|row| row.options).sum();
    let means = day.means(wanted)?;
    Some(Missed {
        options,
        moves: means[MOVES],
        keeps: means[KEEPS],
        rule: means[SIMPLE],
    })
}

pub fn watched<D: PlayedDay>(
    (day, frames): (&D, &[ChainFrame]),
    start: &Start,
    (index, dialled): (Index, &dyn Dialled),
    under: &Under,
) -> Result<Vec<Watched>, NoDay> {
    let judged = start.judged(frames)?;
    let hours = start.hours();
    let seed = seed_of_day(index.name(), day.date());
    let at = |minute: usize| {
        let second = hours.open + minute as u64 * MINUTE;
        let known = start.known(day, second)?;
        let way = RealWay::of(&known, day);
        let dice = dice_at(&known, start.behind.form, seed);
        let paths = paths(&known, &start.behind, dialled, dice)?;
        let (real, spots) = (way.column(), paths.spots());
        let last = spots.minutes() - 1;
        let ends = ENDS.map(|(_, minutes)| {
            let minutes = minutes.map_or(Some(last), |minutes| {
                Some(minutes).filter(|minutes| *minutes < last)
            })?;
            let came = moves(&real, minutes).ranked[0];
            Some(Stands::among(
                moves(&spots, minutes).ranked.into_iter(),
                came,
            ))
        });
        let errors = errors_at(&judged, std::iter::once(second), &[dialled]);
        Ok::<_, NotKnown>(Found {
            missed: After::MARKED.map(|after| missed(&errors, after)),
            ends,
        })
    };
    let starts = every_start().into_iter();
    let starts = starts.filter(|minute| hours.open + *minute as u64 * MINUTE < hours.close);
    let each = starts.map(|minute| Watched {
        date: day.date(),
        start: minute as u16,
        days_left: start.day.days_left as u16,
        under: under.clone(),
        found: at(minute).map_err(|why| why.name().to_string()),
    });
    Ok(each.collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/watch.rs"]
mod tests;
