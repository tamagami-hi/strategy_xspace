use super::*;
use time::macros::datetime;

fn cursor() -> Cursor {
    Cursor {
        at: datetime!(2026-10-30 18:00:00.123456 UTC),
        id: Uuid::now_v7(),
    }
}

#[test]
fn a_cursor_reads_back_as_itself_and_garbage_does_not_read() {
    let cursor = cursor();
    assert_eq!(Cursor::decode(&cursor.encode()), Some(cursor));
    assert_eq!(Cursor::decode("not-base64!"), None);
    assert_eq!(Cursor::decode(&URL_SAFE_NO_PAD.encode("12.nope")), None);
}

#[test]
fn the_limit_defaults_to_50_and_must_be_1_to_500() {
    let default = PageRequest::parse(&PageQuery::default()).unwrap();
    assert_eq!((default.limit, default.cursor), (50, None));
    for limit in [1, 500] {
        let query = PageQuery {
            limit: Some(limit),
            cursor: None,
        };
        assert_eq!(PageRequest::parse(&query).unwrap().limit, limit);
    }
    for limit in [0, 501, -3] {
        let query = PageQuery {
            limit: Some(limit),
            cursor: None,
        };
        assert_eq!(PageRequest::parse(&query), Err(PageError::Limit));
    }
    let bad_cursor = PageQuery {
        limit: None,
        cursor: Some("zz".to_string()),
    };
    assert_eq!(PageRequest::parse(&bad_cursor), Err(PageError::Cursor));
}

#[test]
fn a_full_page_names_the_next_cursor_and_the_last_page_none() {
    let request = PageRequest {
        limit: 2,
        cursor: None,
    };
    let rows = vec![cursor(), cursor(), cursor()];
    let page = Page::from_rows(rows.clone(), &request, 3, |row| *row);
    assert_eq!(page.items, rows[..2]);
    assert_eq!(page.next_cursor, Some(rows[1].encode()));
    assert_eq!(page.total, Some(3));
    let last = Page::from_rows(rows[..2].to_vec(), &request, 2, |row| *row);
    assert_eq!(last.next_cursor, None);
}

#[test]
fn the_total_is_exact_below_10000_rows_and_null_above() {
    let request = PageRequest {
        limit: 1,
        cursor: None,
    };
    let rows: Vec<Cursor> = Vec::new();
    assert_eq!(
        Page::from_rows(rows.clone(), &request, 9_999, |row| *row).total,
        Some(9_999)
    );
    assert_eq!(
        Page::from_rows(rows, &request, 10_000, |row| *row).total,
        None
    );
}

#[test]
fn a_cursor_is_read_back_only_by_the_order_that_gave_it() {
    let given = cursor().encode();
    let page = |order: Order| {
        let page = Page {
            items: Vec::<Cursor>::new(),
            next_cursor: Some(given.clone()),
            total: None,
        };
        order.tagged(page).next_cursor.unwrap()
    };
    for (order, other) in [
        (Order::Oldest, Order::Newest),
        (Order::Newest, Order::Oldest),
    ] {
        let tagged = page(order);
        assert_eq!(order.untagged(Some(&tagged)), Ok(Some(given.clone())));
        assert_eq!(other.untagged(Some(&tagged)), Err(PageError::Cursor));
        assert_eq!(order.untagged(None), Ok(None));
    }
}
