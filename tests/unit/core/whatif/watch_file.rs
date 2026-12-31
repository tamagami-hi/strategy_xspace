use super::*;
use tempfile::TempDir;
use time::macros::date;

const FIRST: Date = date!(2026 - 12 - 28);
const NEXT: Date = date!(2026 - 12 - 29);

fn stands(under: usize) -> Option<Stands> {
    Some(Stands {
        under,
        alike: 0,
        of: 2_000,
    })
}

fn row(date: Date, start: u16, version: &str, close: usize) -> Watched {
    Watched {
        date,
        start,
        days_left: 1,
        under: Under {
            version: version.to_string(),
            source: "FYERS".to_string(),
            sha256: "ab".to_string(),
        },
        found: Ok(Found {
            missed: [
                Some(Missed {
                    options: 40,
                    moves: 1.5,
                    keeps: 1.25,
                    rule: 1.0,
                }),
                None,
            ],
            ends: [stands(1_000), None, stands(close)],
        }),
    }
}

fn refused(date: Date, version: &str) -> Watched {
    Watched {
        found: Err("minutes_missing".to_string()),
        ..row(date, 30, version, 0)
    }
}

#[test]
fn what_was_watched_is_read_back_as_it_was_written() {
    let root = TempDir::new().unwrap();
    let path = watch_file(root.path(), Index::Nifty);
    assert!(path.ends_with("whatif/watch/NIFTY.parquet"));
    assert!(read_watched::<Watched>(&path).unwrap().is_empty());
    let rows = vec![row(FIRST, 30, "one", 5), refused(NEXT, "one")];
    write_watched(&path, &rows).unwrap();
    assert_eq!(read_watched::<Watched>(&path).unwrap(), rows);
    std::fs::write(&path, b"torn").unwrap();
    assert!(read_watched::<Watched>(&path).is_err());
}

#[test]
fn every_start_is_counted_by_itself_and_a_new_version_begins_at_nothing() {
    let rows = [
        row(NEXT, 30, "one", 5),
        row(FIRST, 30, "one", 1_000),
        row(FIRST, 60, "one", 1_995),
        row(NEXT, 60, "one", 150),
        refused(date!(2026 - 12 - 30), "one"),
        row(FIRST, 30, "two", 1_000),
    ];
    let one = record(&rows, "one");
    assert_eq!(
        (one.since, one.days, one.closed_outside),
        (Some(FIRST), 2, 1)
    );
    let close = |record: &Record, start: u16| record.starts[&start][2];
    let expected = Counted {
        days: 2,
        within_90: 1,
        within_50: 1,
        below: 1,
        above: 0,
    };
    assert_eq!(close(&one, 30), expected);
    let expected = Counted {
        days: 2,
        within_90: 1,
        within_50: 0,
        below: 0,
        above: 1,
    };
    assert_eq!(close(&one, 60), expected);
    assert_eq!(one.starts[&30][1], Counted::default());
    let two = record(&rows, "two");
    assert_eq!((two.days, two.closed_outside, two.starts.len()), (1, 0, 1));
    assert_eq!(record(&rows, "three"), Record::default());
}
