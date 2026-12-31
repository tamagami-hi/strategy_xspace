use super::*;
use crate::whatif::watch_file::{read_watched, watch_file, write_watched};
use tempfile::TempDir;
use time::macros::date;

fn row(day: u8, found: Result<usize, &str>) -> BandDay {
    BandDay {
        date: date!(2027 - 01 - 01).replace_day(day).unwrap(),
        days_left: u16::from(day),
        under: Under {
            version: "a rule, a form, a number of dice".to_string(),
            source: "FYERS".to_string(),
            sha256: "ab".to_string(),
        },
        found: found.map_err(str::to_string).map(|under| Stands {
            under,
            alike: 0,
            of: 2_000,
        }),
    }
}

#[test]
fn the_days_of_the_straddle_are_read_back_as_they_were_written_in_a_file_of_their_own() {
    let root = TempDir::new().unwrap();
    let path = band_file(root.path(), Index::Nifty);
    assert!(path.ends_with("whatif/straddle/NIFTY.parquet"));
    assert_ne!(path, watch_file(root.path(), Index::Nifty));
    assert!(read_watched::<BandDay>(&path).unwrap().is_empty());
    let rows = vec![row(1, Ok(0)), row(2, Err("no_minute")), row(3, Ok(1_999))];
    write_watched(&path, &rows).unwrap();
    assert_eq!(read_watched::<BandDay>(&path).unwrap(), rows);
    std::fs::write(&path, b"torn").unwrap();
    assert!(read_watched::<BandDay>(&path).is_err());
}
