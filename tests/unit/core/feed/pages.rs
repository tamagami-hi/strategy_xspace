use super::*;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::MatrixKind;
use crate::archive::source::opens::take;
use crate::feed::address::Origin;
use crate::feed::page::Position;
use crate::feed::series::tests::{asked, combined, feed, first_option, nifty, stored, whole_day};
use time::Date;
use time::macros::date;

struct Day {
    date: Date,
    archive: tempfile::TempDir,
    option: String,
}

fn day(text: &str, date: Date) -> Day {
    let archive = combined(text, &["", ".p2"]);
    let columns = DayColumns::open(archive.path(), nifty(), date, &[]).unwrap();
    Day {
        date,
        option: first_option(&columns, 0),
        archive,
    }
}

fn days() -> [Day; 3] {
    [
        day("2026-08-31", date!(2026 - 08 - 31)),
        day("2026-09-01", date!(2026 - 09 - 01)),
        day("2026-10-29", date!(2026 - 10 - 29)),
    ]
}

fn chain(feed: &Feed, option: &str) -> Vec<Asked> {
    vec![
        asked(feed, option, None, &["ltp", "oi"]),
        asked(feed, "IDX:NSE:NIFTY", None, &["spot_price"]),
    ]
}

fn origins(feed: &Feed, option: &str) -> Vec<Asked> {
    let index_fno = Some(Origin::Matrix(MatrixKind::IndexFno));
    vec![
        asked(feed, option, None, &["ltp", "oi"]),
        asked(feed, "IDX:NSE:NIFTY", index_fno, &["ltp", "depth"]),
        asked(feed, "IDX:NSE:NIFTY", None, &["spot_price"]),
        asked(feed, "EQ:NSE:RELIANCE", None, &["ltp", "volume"]),
    ]
}

fn second_bytes(query: &[Asked]) -> usize {
    query.iter().map(Asked::row_bytes).sum()
}

fn paged(feed: &Feed, query: &[Asked], range: Range, bytes: usize) -> Vec<Read> {
    let mut reads = Vec::new();
    let mut after: Option<Position> = None;
    loop {
        let page = Page {
            after,
            rows: usize::MAX,
            bytes,
        };
        let mut read = feed.read_page(query, range, page).unwrap();
        after = whole_seconds(&mut read);
        reads.push(read);
        if after.is_none() {
            return reads;
        }
    }
}

fn walked(feed: &Feed, query: &[Asked], range: Range, bytes: usize) -> Vec<Read> {
    let mut reads = Vec::new();
    feed.walk_pages(query, range, bytes, &mut |read| {
        reads.push(read);
        ControlFlow::Continue(())
    })
    .unwrap();
    reads
}

#[test]
fn walked_pages_equal_the_paged_reads() {
    for day in days() {
        let cache = tempfile::tempdir().unwrap();
        stored(day.archive.path(), cache.path(), day.date);
        let plain = feed(day.archive.path().to_path_buf(), None);
        let wrapped = feed(day.archive.path().to_path_buf(), Some(cache.path()));
        let range = whole_day(day.date);
        for feed in [&plain, &wrapped] {
            let mut queries = vec![chain(feed, &day.option)];
            if day.date == date!(2026 - 10 - 29) {
                queries.push(origins(feed, &day.option));
            }
            for query in queries {
                let second = second_bytes(&query);
                for bytes in [
                    1,
                    second / 2,
                    second,
                    second * 3 / 2,
                    2 * second,
                    usize::MAX,
                ] {
                    let expected = paged(feed, &query, range, bytes);
                    let rows: usize = expected.iter().map(|read| read.rows.len()).sum();
                    assert!(bytes <= second || rows > 0);
                    assert_eq!(walked(feed, &query, range, bytes), expected, "{bytes}");
                }
            }
        }
    }
}

#[test]
fn pages_open_each_segment_once() {
    for day in days() {
        let plain = feed(day.archive.path().to_path_buf(), None);
        let range = whole_day(day.date);
        let mut queries = vec![chain(&plain, &day.option)];
        if day.date == date!(2026 - 10 - 29) {
            queries.push(origins(&plain, &day.option));
        }
        for query in queries {
            take(day.archive.path());
            assert_eq!(walked(&plain, &query, range, usize::MAX).len(), 1);
            let whole = take(day.archive.path());
            let pages = walked(&plain, &query, range, second_bytes(&query) * 3 / 2).len();
            let paged = take(day.archive.path());
            assert!(pages >= 2, "{pages}");
            assert!(!paged.is_empty());
            assert_eq!(paged, whole, "over {pages} pages");
            if day.date != date!(2026 - 09 - 01) {
                assert!(whole.values().all(|count| count.opened == 2), "{whole:?}");
            }
        }
    }
}
