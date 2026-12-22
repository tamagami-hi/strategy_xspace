use super::address::Origin;
use super::page::{Filling, Page, Position, whole_seconds};
use super::read_archive::{
    chain_cursors, chain_page, matrix_cursors, matrix_page, open_chain, open_matrix, selectors_of,
};
use super::read_store::{Member, PASS_BYTES, members_of, read_store};
use super::series::{Asked, Facts, Range, Read, Row, Selector, Walk, date_of, groups, untrusted};
use super::{Feed, FeedError};
use crate::archive::chain::axes::DayAxes;
use crate::archive::chain::scan::{ChainFormat, DayScan};
use crate::archive::cursor::Cursor;
use crate::archive::layout::{ChainDayFiles, MatrixDayFiles, MatrixKind, Underlying};
use crate::archive::matrix::scan::{MatrixDayScan, MatrixFormat};
use crate::store::read::StoredSource;
use std::mem::take;
use std::ops::ControlFlow;
use time::Date;

enum Held {
    Stored(StoredSource, Vec<Member>),
    Chain(Underlying, ChainDayFiles, DayAxes),
    Matrix(MatrixKind, MatrixDayFiles, MatrixDayScan),
}

enum Source<'h> {
    Stored(&'h StoredSource, &'h [Member]),
    Chain(&'h DayScan, Vec<Cursor<'h, ChainFormat>>),
    Matrix(&'h MatrixDayScan, Vec<Cursor<'h, MatrixFormat>>),
}

struct Group<'a> {
    origin: Origin,
    members: Vec<usize>,
    asked: Vec<&'a Asked>,
}

#[derive(Clone, Copy)]
struct Day<'f> {
    feed: &'f Feed,
    date: Date,
    range: Range,
}

impl<'f> Day<'f> {
    fn walk<'w>(self, group: &'w Group<'_>, page: Page) -> Walk<'w>
    where
        'f: 'w,
    {
        Walk {
            feed: self.feed,
            origin: group.origin,
            date: self.date,
            group: &group.asked,
            range: self.range,
            resume_ms: page.resume_ms(),
            pass_bytes: page.bytes.min(PASS_BYTES),
            latest_only: false,
        }
    }

    fn held(self, group: &Group<'_>) -> Result<Held, FeedError> {
        let walk = self.walk(group, Page::WHOLE);
        if let Some(stored) = self.feed.stored_source(group.origin, self.date)
            && let Some(members) = members_of(&walk, &stored)
        {
            return Ok(Held::Stored(stored, members));
        }
        Ok(match group.origin {
            Origin::Chain(underlying) => {
                let (files, axes) = open_chain(self.feed, underlying, self.date)?;
                Held::Chain(underlying, files, axes)
            }
            Origin::Matrix(kind) => {
                let (files, scan) = open_matrix(self.feed, kind, self.date)?;
                Held::Matrix(kind, files, scan)
            }
        })
    }
}

fn source(held: &Held, date: Date) -> Source<'_> {
    match held {
        Held::Stored(stored, members) => Source::Stored(stored, members),
        Held::Chain(underlying, files, axes) => Source::Chain(
            axes.scan(),
            chain_cursors(files, axes.scan(), (*underlying, date)),
        ),
        Held::Matrix(kind, files, scan) => {
            Source::Matrix(scan, matrix_cursors(files, scan, (*kind, date)))
        }
    }
}

#[derive(Default)]
struct Resume {
    facts: Option<Facts>,
    pending: Vec<Row>,
    walked: Option<Position>,
    done: bool,
}

type PageOf<'p> =
    dyn FnMut(&Walk<'_>, &mut dyn FnMut(Row) -> ControlFlow<()>) -> Result<Facts, FeedError> + 'p;

impl Resume {
    fn walk(
        &mut self,
        filling: &mut Filling<'_>,
        walk: &mut Walk<'_>,
        page_of: &mut PageOf<'_>,
    ) -> Result<Facts, FeedError> {
        let mut pending = take(&mut self.pending).into_iter();
        let replayed = pending.by_ref().any(|row| filling.keep(row).is_break());
        self.pending = pending.collect();
        if let (Some(facts), true) = (&self.facts, replayed || self.done) {
            return Ok(facts.clone());
        }
        let after = self.walked.max(filling.after());
        filling.skip_through(after);
        walk.resume_ms = after.map_or(0, |after| after.timestamp_ms);
        let facts = page_of(walk, &mut |row| filling.take(row))?;
        self.facts = Some(facts.clone());
        Ok(facts)
    }
}

struct Stream<'a, 'h> {
    group: &'a Group<'a>,
    selectors: Vec<Selector>,
    source: Result<Source<'h>, FeedError>,
    resume: Resume,
}

struct Filled {
    rows: Vec<Row>,
    stopped: bool,
    facts: Facts,
}

impl Stream<'_, '_> {
    fn keeps_rows(&self) -> bool {
        matches!(self.source, Ok(Source::Chain(..) | Source::Matrix(..)))
    }

    fn fill(&mut self, day: Day<'_>, page: Page) -> Result<Filled, FeedError> {
        let Stream {
            group,
            selectors,
            source,
            resume,
        } = self;
        let mut walk = day.walk(group, page);
        let mut filling = Filling::new(page, &group.members);
        let facts = match source.as_mut().map_err(|error| error.clone())? {
            Source::Stored(stored, members) => {
                read_store(&walk, stored, members, &mut |row| filling.take(row))?
            }
            Source::Chain(scan, cursors) => {
                resume.walk(&mut filling, &mut walk, &mut |walk, sink| {
                    chain_page(walk, (scan, cursors, selectors), sink)
                })?
            }
            Source::Matrix(scan, cursors) => {
                resume.walk(&mut filling, &mut walk, &mut |walk, sink| {
                    matrix_page(walk, (scan, cursors, selectors), sink)
                })?
            }
        };
        untrusted(&walk, &facts)?;
        let (rows, stopped) = filling.finish();
        resume.walked = resume.walked.max(rows.last().map(Row::position));
        resume.done |= !stopped;
        Ok(Filled {
            rows,
            stopped,
            facts,
        })
    }
}

fn read_of(
    day: Day<'_>,
    streams: &mut [Stream<'_, '_>],
    page: Page,
) -> Result<(Read, Vec<Row>), FeedError> {
    let mut read = Read {
        stored: true,
        ..Read::default()
    };
    let mut more = false;
    let mut left = Vec::new();
    for stream in streams.iter_mut() {
        let filled = stream.fill(day, page)?;
        read.stored &= filled.facts.stored;
        read.axis_untrusted |= filled.facts.axis_untrusted;
        read.gaps.extend(filled.facts.gaps);
        read.rows.extend(filled.rows);
        read.rows.sort_by_key(Row::position);
        let cut = page.split(&mut read.rows);
        more |= !cut.is_empty() || filled.stopped;
        left.extend(cut);
    }
    read.gaps.sort_by_key(|gap| (gap.from_ms, gap.to_ms));
    read.gaps.dedup();
    read.next = read.rows.last().filter(|_| more).map(Row::position);
    Ok((read, left))
}

fn last_second(read: &Read) -> Vec<Row> {
    match (read.next, read.rows.last()) {
        (Some(_), Some(last)) => {
            let at = read
                .rows
                .partition_point(|row| row.timestamp_ms < last.timestamp_ms);
            read.rows[at..].to_vec()
        }
        _ => Vec::new(),
    }
}

impl Feed {
    pub fn walk_pages(
        &self,
        asked: &[Asked],
        range: Range,
        page_bytes: usize,
        sink: &mut dyn FnMut(Read) -> ControlFlow<()>,
    ) -> Result<(), FeedError> {
        let day = Day {
            feed: self,
            date: date_of(&range)?,
            range,
        };
        let groups: Vec<Group<'_>> = groups(asked)
            .map(|(origin, members)| Group {
                origin,
                asked: members.iter().map(|at| &asked[*at]).collect(),
                members,
            })
            .collect();
        let held: Vec<Result<Held, FeedError>> =
            groups.iter().map(|group| day.held(group)).collect();
        let mut owners = vec![0; asked.len()];
        let mut streams: Vec<Stream<'_, '_>> = Vec::with_capacity(groups.len());
        for (at, (group, held)) in groups.iter().zip(&held).enumerate() {
            for member in &group.members {
                owners[*member] = at;
            }
            streams.push(Stream {
                group,
                selectors: selectors_of(&group.asked, group.origin),
                source: held
                    .as_ref()
                    .map(|held| source(held, day.date))
                    .map_err(Clone::clone),
                resume: Resume::default(),
            });
        }
        let mut after = None;
        loop {
            let page = Page {
                after,
                rows: usize::MAX,
                bytes: page_bytes,
            };
            let (mut read, left) = read_of(day, &mut streams, page)?;
            let tail = last_second(&read);
            after = whole_seconds(&mut read);
            for row in left.into_iter().chain(tail) {
                let stream = &mut streams[owners[row.instrument]];
                if stream.keeps_rows() {
                    stream.resume.pending.push(row);
                }
            }
            for stream in &mut streams {
                stream.resume.pending.sort_by_key(Row::position);
            }
            if sink(read).is_break() || after.is_none() {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/pages.rs"]
mod tests;
