use super::*;
use crate::registry::log::read_log;
use crate::registry::support::{fixture_archive, log_file, registered};
use time::macros::date;

fn fixture_groups() -> Vec<Group> {
    let (folder, _) = registered(&fixture_archive());
    groups(&read_log(&log_file(folder.path())).registry)
}

#[test]
fn the_fixture_registry_groups_its_ids_by_underlying_then_kind() {
    let found: Vec<(String, &str, u64, u32, u32)> = fixture_groups()
        .into_iter()
        .map(|group| {
            (
                group.underlying,
                group.kind.name(),
                group.ids,
                group.first_id,
                group.last_id,
            )
        })
        .collect();
    let expected = [
        ("BANKNIFTY", "index_option", 14, 28, 41),
        ("BANKNIFTY", "index_spot", 1, 27, 27),
        ("INDIAVIX", "india_vix", 1, 2, 2),
        ("NIFTY", "index_option", 228, 3, 245),
        ("NIFTY", "index_spot", 1, 1, 1),
    ];
    let expected: Vec<(String, &str, u64, u32, u32)> = expected
        .into_iter()
        .map(|(underlying, kind, ids, first, last)| {
            (underlying.to_string(), kind, ids, first, last)
        })
        .collect();
    assert_eq!(found, expected);
    assert_eq!(found.iter().map(|group| group.2).sum::<u64>(), 245);
}

#[test]
fn each_group_names_its_first_and_last_keys_and_days_seen() {
    let found: Vec<(String, String, Option<time::Date>, Option<time::Date>)> = fixture_groups()
        .into_iter()
        .map(|group| {
            (
                group.first_key,
                group.last_key,
                group.first_day_seen,
                group.last_day_seen,
            )
        })
        .collect();
    let september_1 = Some(date!(2026 - 09 - 01));
    let (first, last) = (Some(date!(2026 - 08 - 27)), Some(date!(2026 - 10 - 29)));
    let expected = [
        (
            "OPT:NFO:BANKNIFTY:2026-09-29:5470000:CE",
            "OPT:NFO:BANKNIFTY:2026-09-29:5530000:PE",
            september_1,
            september_1,
        ),
        (
            "IDX:NSE:BANKNIFTY",
            "IDX:NSE:BANKNIFTY",
            september_1,
            september_1,
        ),
        ("IDX:NSE:INDIAVIX", "IDX:NSE:INDIAVIX", first, last),
        (
            "OPT:NFO:NIFTY:2026-09-01:2450000:CE",
            "OPT:NFO:NIFTY:2026-11-03:2850000:PE",
            first,
            last,
        ),
        ("IDX:NSE:NIFTY", "IDX:NSE:NIFTY", first, last),
    ];
    let expected: Vec<(String, String, Option<time::Date>, Option<time::Date>)> = expected
        .into_iter()
        .map(|(first_key, last_key, first, last)| {
            (first_key.to_string(), last_key.to_string(), first, last)
        })
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn an_empty_registry_has_no_group() {
    assert!(groups(&Registry::default()).is_empty());
}
