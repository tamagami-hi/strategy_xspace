use super::*;
use std::cell::RefCell;
use time::macros::date;

const DAYS: [Date; 3] = [
    date!(2026 - 10 - 27),
    date!(2026 - 10 - 28),
    date!(2026 - 10 - 29),
];

fn minute(date: Date, minute: u64, instrument: usize) -> CandleRow {
    let ts_open_ms = day_start_ms(date) + (9 * 60 + 15 + minute) * 60_000;
    CandleRow {
        instrument,
        ts_open_ms,
        ts_close_ms: ts_open_ms + 60_000,
        open: 100,
        high: 110,
        low: 90,
        close: 105,
        volume: Some(minute),
        oi: None,
        gapped: Some(0),
        partial: Some(false),
        built: None,
        greeks: [None; 5],
    }
}

fn day_of(date: Date) -> DayRows {
    let rows = match date.day() {
        28 => Vec::new(),
        _ => (0..4)
            .flat_map(|at| [minute(date, at, 0), minute(date, at, 1)])
            .collect(),
    };
    DayRows {
        rows,
        refused_frames: u64::from(date.day() == 29),
        axis_untrusted: false,
        day_files: Default::default(),
    }
}

fn whole() -> PageAsk {
    PageAsk {
        from_ms: 0,
        to_ms: u64::MAX,
        after: None,
        rows: usize::MAX,
        bytes: usize::MAX,
    }
}

fn one_row(_: &CandleRow) -> usize {
    1
}

fn walked(ask: PageAsk, late: bool, reads: &RefCell<Vec<Date>>) -> CandlePage {
    walk(&DAYS, ask, &one_row, &|| late, |date| {
        reads.borrow_mut().push(date);
        Ok(day_of(date))
    })
    .unwrap()
}

fn joined(rows: usize, late: bool) -> (Vec<CandleRow>, Vec<Vec<Date>>, usize) {
    let mut ask = PageAsk { rows, ..whole() };
    let (mut all, mut reads, mut pages) = (Vec::new(), Vec::new(), 0);
    loop {
        let read = RefCell::new(Vec::new());
        let page = walked(ask, late, &read);
        pages += 1;
        all.extend(page.rows.clone());
        reads.push(read.into_inner());
        match page.next {
            Some(next) => ask.after = Some(next),
            None => return (all, reads, pages),
        }
    }
}

#[test]
fn the_pages_joined_equal_the_whole_answer_at_every_page_size() {
    let read = RefCell::new(Vec::new());
    let whole_page = walked(whole(), false, &read);
    assert_eq!(whole_page.rows.len(), 16);
    assert_eq!(whole_page.next, None);
    assert_eq!(whole_page.refused_frames, 1);
    for rows in [1, 7, 8, 9, 100] {
        let (all, reads, _) = joined(rows, false);
        assert_eq!(all, whole_page.rows, "{rows} a page");
        for (page, read) in reads.iter().enumerate() {
            let mut sorted = read.clone();
            sorted.dedup();
            assert_eq!(&sorted, read, "page {page} read a day twice");
        }
        for pair in reads.windows(2) {
            let (before, after) = (&pair[0], &pair[1]);
            if let (Some(last), Some(first)) = (before.last(), after.first()) {
                assert!(
                    first >= last,
                    "{rows} a page: an earlier day was read again"
                );
            }
        }
    }
}

#[test]
fn a_late_page_ends_after_its_day_and_the_pages_still_join() {
    let read = RefCell::new(Vec::new());
    let first = walked(whole(), true, &read);
    assert_eq!(read.into_inner(), vec![DAYS[0]]);
    assert_eq!(first.cut, Some(Cut::Time));
    assert_eq!(first.rows.len(), 8);
    let (all, reads, pages) = joined(usize::MAX, true);
    assert_eq!(pages, 3);
    assert_eq!(reads[1], vec![DAYS[1]]);
    assert_eq!(all, walked(whole(), false, &RefCell::new(Vec::new())).rows);
}

#[test]
fn a_late_page_may_hold_no_rows_and_still_go_on() {
    let ask = PageAsk {
        after: Some(Position {
            timestamp_ms: day_end_ms(DAYS[0]),
            instrument: usize::MAX,
        }),
        ..whole()
    };
    let read = RefCell::new(Vec::new());
    let page = walked(ask, true, &read);
    assert_eq!(read.into_inner(), vec![DAYS[1]]);
    assert!(page.rows.is_empty());
    assert_eq!(
        page.next,
        Some(Position {
            timestamp_ms: day_end_ms(DAYS[1]),
            instrument: usize::MAX,
        })
    );
}

#[test]
fn only_candles_closed_in_the_range_are_answered() {
    let ten = day_start_ms(DAYS[0]) + (9 * 60 + 17) * 60_000;
    let ask = PageAsk {
        from_ms: ten - 60_000,
        to_ms: ten,
        ..whole()
    };
    let page = walked(ask, false, &RefCell::new(Vec::new()));
    assert_eq!(page.rows.len(), 2);
    assert!(page.rows.iter().all(|row| row.ts_close_ms == ten));
    let nothing = PageAsk {
        from_ms: 0,
        to_ms: 1,
        ..whole()
    };
    let empty = walked(nothing, false, &RefCell::new(Vec::new()));
    assert!(empty.rows.is_empty());
    assert_eq!(empty.next, None);
}

#[test]
fn a_full_page_cuts_at_its_bytes_too() {
    let ask = PageAsk {
        bytes: 3,
        ..whole()
    };
    let page = walked(ask, false, &RefCell::new(Vec::new()));
    assert_eq!(page.rows.len(), 3);
    assert_eq!(page.cut, Some(Cut::Limit));
    assert_eq!(page.next, page.rows.last().map(CandleRow::position));
}
