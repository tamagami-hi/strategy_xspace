use super::*;
use crate::replay::whatif::installed::tests::Ready;
use ssp_core::whatif::luck::Stands;
use ssp_core::whatif::watch::Under;
use ssp_core::whatif::watch_file::write_watched;
use time::macros::date;

fn row(day: i64, version: &str, is_inside: bool) -> BandDay {
    BandDay {
        date: date!(2027 - 01 - 01) + time::Duration::days(day),
        days_left: 0,
        under: Under {
            version: version.to_string(),
            source: "FYERS".to_string(),
            sha256: "ab".to_string(),
        },
        found: Ok(Stands {
            under: if is_inside { 1_000 } else { 0 },
            alike: 0,
            of: 2_000,
        }),
    }
}

#[test]
fn the_straddle_s_band_is_told_after_each_counted_day_beside_a_watch_that_has_none() {
    let (ready, data) = (Ready::shared(), tempfile::tempdir().unwrap());
    let installed = &*ready.installed;
    let told = || watch_view(Some(data.path()), Some(installed));
    let nothing = json!({"last_days": 20, "after_each_day": []});
    assert_eq!(told()["straddle_band"], nothing);
    let (file, version) = (
        band_file(data.path(), installed.ground.index()),
        installed.version(),
    );
    let mut rows: Vec<BandDay> = (0..21).map(|at| row(at, &version, at % 3 > 0)).collect();
    rows.push(row(30, "another", true));
    write_watched(&file, &rows).unwrap();
    let watch = told();
    assert_eq!(watch["reason"], "not_opened_yet");
    let days = watch["straddle_band"]["after_each_day"].as_array().unwrap();
    assert_eq!(days.len(), 21);
    let first = json!({"day": "2027-01-01", "counted": 1, "inside": 0, "warns": false});
    let last = json!({"day": "2027-01-21", "counted": 20, "inside": 14, "warns": false});
    let before = json!({"day": "2027-01-20", "counted": 20, "inside": 13, "warns": true});
    assert_eq!([&days[0], &days[19], &days[20]], [&first, &before, &last]);

    std::fs::write(&file, b"torn").unwrap();
    let torn = json!({"last_days": 20, "after_each_day": [], "reason": "unread"});
    assert_eq!(told()["straddle_band"], torn);
    assert_eq!(watch_view(None, None)["straddle_band"], nothing);
}
