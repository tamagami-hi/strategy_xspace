use super::*;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::MatrixKind;
use crate::feed::Feed;
use crate::feed::address::Origin;
use crate::feed::series::tests::{asked, combined, feed, first_option, nifty, stored, whole_day};
use crate::feed::series::{Asked, Range, Read, Walk, walk_group};
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);

struct Fixture {
    plain: Feed,
    wrapped: Feed,
    option: String,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

fn fixture() -> Fixture {
    let archive = combined("2026-10-29", &["", ".p2"]);
    let cache = tempfile::tempdir().unwrap();
    stored(archive.path(), cache.path(), DAY);
    let day = DayColumns::open(archive.path(), nifty(), DAY, &[]).unwrap();
    Fixture {
        plain: feed(archive.path().to_path_buf(), None),
        wrapped: feed(archive.path().to_path_buf(), Some(cache.path())),
        option: first_option(&day, 0),
        _folders: (archive, cache),
    }
}

fn two_origins(feed: &Feed, option: &str) -> Vec<Asked> {
    let index_fno = Some(Origin::Matrix(MatrixKind::IndexFno));
    vec![
        asked(feed, option, None, &["ltp", "oi"]),
        asked(feed, "IDX:NSE:NIFTY", index_fno, &["ltp", "depth"]),
        asked(feed, "IDX:NSE:NIFTY", None, &["spot_price"]),
    ]
}

fn pages(feed: &Feed, query: &[Asked], range: Range, rows: usize, bytes: usize) -> Vec<Read> {
    let mut read = Vec::new();
    let mut after = None;
    loop {
        let page = Page { after, rows, bytes };
        let one = feed.read_page(query, range, page).unwrap();
        after = one.next;
        read.push(one);
        if after.is_none() {
            return read;
        }
    }
}

fn assert_each_row_comes_once(feed: &Feed, query: &[Asked]) {
    let range = whole_day(DAY);
    let whole = feed.read(query, range).unwrap();
    assert!(whole.rows.len() > 5);
    assert_eq!(whole.next, None);
    let read = pages(feed, query, range, 3, usize::MAX);
    assert!(read.len() >= whole.rows.len() / 3);
    assert!(read.iter().all(|page| page.rows.len() <= 3));
    assert!(read.iter().all(|page| page.gaps == whole.gaps));
    let joined: Vec<Row> = read.into_iter().flat_map(|page| page.rows).collect();
    assert_eq!(joined, whole.rows);
}

#[test]
fn what_an_asked_row_is_said_to_hold_is_what_its_row_holds() {
    let feed = feed(combined("2026-10-29", &[""]).path().to_path_buf(), None);
    let index_fno = Some(Origin::Matrix(MatrixKind::IndexFno));
    let one = asked(&feed, "IDX:NSE:NIFTY", index_fno, &["ltp", "depth"]);
    let row = Row {
        timestamp_ms: 0,
        instrument: 0,
        values: vec![
            Some(Value::Price(1)),
            Some(Value::Depth(vec![Level::default(); DEPTH_LEVELS])),
        ],
    };
    assert_eq!(one.row_bytes(), row.held_bytes());
}

#[test]
fn pages_over_the_archive_give_every_row_once_in_order() {
    let fixture = fixture();
    let query = two_origins(&fixture.plain, &fixture.option);
    assert_each_row_comes_once(&fixture.plain, &query);
}

#[test]
fn pages_over_the_store_give_every_row_once_in_order() {
    let fixture = fixture();
    let query = two_origins(&fixture.wrapped, &fixture.option);
    assert!(fixture.wrapped.read(&query, whole_day(DAY)).unwrap().stored);
    assert_each_row_comes_once(&fixture.wrapped, &query);
}

#[test]
fn a_page_ends_at_its_bytes_before_its_rows_and_always_holds_a_row() {
    let fixture = fixture();
    let query = two_origins(&fixture.plain, &fixture.option);
    let range = whole_day(DAY);
    let whole = fixture.plain.read(&query, range).unwrap();
    let read = pages(&fixture.plain, &query, range, usize::MAX, 1);
    assert_eq!(read.len(), whole.rows.len());
    assert!(read.iter().all(|page| page.rows.len() == 1));
}

#[test]
fn a_rows_weight_counts_the_levels_of_its_depth() {
    let row = |value: Value| Row {
        timestamp_ms: 1,
        instrument: 0,
        values: vec![Some(value)],
    };
    let depth = row(Value::Depth(vec![Level::default(); 5])).held_bytes();
    let price = row(Value::Price(1)).held_bytes();
    assert_eq!(depth - price, 5 * size_of::<Level>());
}

fn delivered(feed: &Feed, query: &[Asked], most: usize) -> usize {
    let group: Vec<&Asked> = query.iter().collect();
    let walk = Walk {
        feed,
        origin: query[0].origin,
        date: DAY,
        group: &group,
        range: whole_day(DAY),
        resume_ms: 0,
        pass_bytes: usize::MAX,
        latest_only: false,
    };
    let mut count = 0;
    walk_group(&walk, &mut |_| {
        count += 1;
        if count == most {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .unwrap();
    count
}

#[test]
fn a_reader_stops_walking_the_day_when_its_page_is_full() {
    let fixture = fixture();
    for feed in [&fixture.plain, &fixture.wrapped] {
        let query = [asked(feed, "IDX:NSE:NIFTY", None, &["spot_price"])];
        assert!(feed.read(&query, whole_day(DAY)).unwrap().rows.len() > 2);
        assert_eq!(delivered(feed, &query, 2), 2);
    }
}

#[test]
fn a_cursor_reads_back_as_its_position_and_anything_else_is_refused() {
    let position = Position {
        timestamp_ms: 1_793_245_502_000,
        instrument: 3,
    };
    assert_eq!(Position::parse(&position.cursor()), Ok(position));
    for text in ["", "12", "x-1", "1-x", "-", "1-2-3"] {
        assert_eq!(Position::parse(text).unwrap_err().code(), "bad_request");
    }
}
