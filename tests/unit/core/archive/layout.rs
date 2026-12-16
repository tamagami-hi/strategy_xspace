use super::*;
use crate::archive::support::{fixtures, named};
use std::fs;
use time::macros::date;

fn day_list(listing: &ChainListing) -> Vec<(&str, Date)> {
    listing
        .days
        .iter()
        .map(|day| (day.underlying.name(), day.date))
        .collect()
}

fn folder_with(names: &[&str]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let nifty = root.path().join("INDICES/NIFTY");
    fs::create_dir_all(&nifty).unwrap();
    for name in names {
        fs::write(nifty.join(name), b"").unwrap();
    }
    root
}

#[test]
fn an_underlying_is_any_name_of_capital_letters_and_digits_of_1_to_31_bytes() {
    let longest = "N".repeat(31);
    for name in ["NIFTY", "NIFTYNXT50", "SENSEX", "A", "50", longest.as_str()] {
        let underlying = Underlying::from_name(name);
        assert_eq!(
            underlying.map(|u| u.name().to_string()),
            Some(name.to_string())
        );
    }
    let too_long = "N".repeat(32);
    for name in [
        "",
        too_long.as_str(),
        "nifty",
        "Nifty",
        "NIFTY-50",
        "NIFTY 50",
        "M&M",
        "NIFTY\u{0}",
        "NİFTY",
    ] {
        assert_eq!(Underlying::from_name(name), None, "{name:?}");
    }
    assert_eq!(format!("{:?}", named("NIFTY")), "Underlying(\"NIFTY\")");
}

#[test]
fn the_sid_10_symbols_are_tradingsymbols_and_no_archive_folders() {
    let longest = "Ü".repeat(15);
    for name in [
        "M&M",
        "BAJAJ-AUTO",
        "GVT&D",
        "NAM-INDIA",
        "INFY",
        longest.as_str(),
    ] {
        let underlying = Underlying::of_tradingsymbol(name);
        assert_eq!(
            underlying.map(|u| u.name().to_string()),
            Some(name.to_string()),
            "{name:?}"
        );
        if name != "INFY" {
            assert_eq!(Underlying::from_name(name), None, "{name:?}");
        }
    }
    let too_long = "N".repeat(32);
    for name in ["", "A:B", "M&M\u{0}", too_long.as_str()] {
        assert_eq!(Underlying::of_tradingsymbol(name), None, "{name:?}");
    }
}

#[test]
fn underlyings_are_ordered_by_their_names_bytes() {
    let mut names = [
        "SENSEX",
        "NIFTYNXT50",
        "NIFTY",
        "MIDCPNIFTY",
        "BANKNIFTY",
        "NIFTY50",
        "FINNIFTY",
        "BANKEX",
    ]
    .map(named);
    names.sort();
    let sorted: Vec<&str> = names.iter().map(Underlying::name).collect();
    assert_eq!(
        sorted,
        [
            "BANKEX",
            "BANKNIFTY",
            "FINNIFTY",
            "MIDCPNIFTY",
            "NIFTY",
            "NIFTY50",
            "NIFTYNXT50",
            "SENSEX"
        ]
    );
    let mut bytes: Vec<&str> = sorted.clone();
    bytes.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    assert_eq!(bytes, sorted);
    assert!(named("A") < named("AB") && named("AB") < named("B"));
}

#[test]
fn the_fixture_archive_lists_its_days_by_underlying_then_date() {
    let listing = list_chain_days(&fixtures().join("archive"), None).unwrap();
    assert_eq!(
        day_list(&listing),
        [
            ("BANKNIFTY", date!(2026 - 09 - 01)),
            ("NIFTY", date!(2026 - 08 - 27)),
            ("NIFTY", date!(2026 - 08 - 31)),
            ("NIFTY", date!(2026 - 09 - 01)),
            ("NIFTY", date!(2026 - 10 - 29)),
        ]
    );
}

#[test]
fn a_day_lists_its_base_then_its_p2() {
    let listing = list_chain_days(&fixtures().join("archive"), Some(named("NIFTY"))).unwrap();
    let day = listing
        .days
        .iter()
        .find(|day| day.date == date!(2026 - 08 - 31))
        .unwrap();
    let segments: Vec<_> = day
        .segments
        .iter()
        .map(|s| (s.segment, s.relative.as_str()))
        .collect();
    assert_eq!(
        segments,
        [
            (1, "INDICES/NIFTY/2026-08-31.bin.zst"),
            (2, "INDICES/NIFTY/2026-08-31.p2.bin.zst"),
        ]
    );
    assert!(
        day.segments[1]
            .path
            .ends_with("archive/INDICES/NIFTY/2026-08-31.p2.bin.zst")
    );
}

#[test]
fn segments_sort_by_number_so_p10_follows_p2() {
    let root = folder_with(&[
        "2026-09-01.p10.bin.zst",
        "2026-09-01.p2.bin.zst",
        "2026-09-01.bin.zst",
        "2026-09-01.p3.bin.zst",
    ]);
    let listing = list_chain_days(root.path(), None).unwrap();
    let numbers: Vec<_> = listing.days[0].segments.iter().map(|s| s.segment).collect();
    assert_eq!(numbers, [1, 2, 3, 10]);
}

#[test]
fn the_dotfile_is_listed_as_ignored_and_never_becomes_a_segment() {
    let listing = list_chain_days(&fixtures().join("archive"), None).unwrap();
    assert_eq!(
        listing.ignored,
        [Ignored {
            relative: "INDICES/NIFTY/.2026-10-29.bin.zst.k3j2.tmp".to_string(),
            reason: IgnoredReason::Dotfile,
        }]
    );
    let segments = listing.days.iter().flat_map(|day| &day.segments);
    assert!(segments.clone().all(|s| !s.relative.contains("/.")));
    assert_eq!(segments.count(), 6);
}

#[test]
fn names_that_are_not_day_files_are_listed_and_never_read() {
    let names = [
        "2026-09-01.bin",
        "notes.txt",
        "2026-9-1.bin.zst",
        "2026-09-01.p1.bin.zst",
        "2026-09-01.p02.bin.zst",
        "2026-02-30.bin.zst",
    ];
    let root = folder_with(&names);
    fs::create_dir(root.path().join("INDICES/NIFTY/2026-09-03.bin.zst")).unwrap();
    let listing = list_chain_days(root.path(), None).unwrap();
    assert!(listing.days.is_empty());
    let mut ignored: Vec<_> = listing
        .ignored
        .iter()
        .map(|i| (i.relative.as_str(), i.reason))
        .collect();
    ignored.sort_unstable();
    let mut expected: Vec<_> = names
        .iter()
        .chain(["2026-09-03.bin.zst"].iter())
        .map(|name| format!("INDICES/NIFTY/{name}"))
        .collect();
    expected.sort_unstable();
    let found: Vec<_> = ignored.iter().map(|(path, _)| path.to_string()).collect();
    assert_eq!(found, expected);
    assert!(
        ignored
            .iter()
            .all(|(_, reason)| *reason == IgnoredReason::NotADayFile)
    );
}

#[test]
fn a_folder_of_any_underlying_s_name_is_listed_in_byte_order_and_others_are_ignored() {
    let root = folder_with(&["2026-09-01.bin.zst"]);
    for folder in ["NIFTYNXT50", "SENSEX"] {
        let path = root.path().join("INDICES").join(folder);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("2026-09-01.bin.zst"), b"").unwrap();
    }
    for folder in ["nifty", "NIFTY-50", ".cache"] {
        fs::create_dir_all(root.path().join("INDICES").join(folder)).unwrap();
    }
    fs::write(root.path().join("INDICES/README"), b"").unwrap();
    let listing = list_chain_days(root.path(), None).unwrap();
    assert_eq!(
        day_list(&listing),
        [
            ("NIFTY", date!(2026 - 09 - 01)),
            ("NIFTYNXT50", date!(2026 - 09 - 01)),
            ("SENSEX", date!(2026 - 09 - 01)),
        ]
    );
    let ignored: Vec<_> = listing
        .ignored
        .iter()
        .map(|i| (i.relative.as_str(), i.reason.name()))
        .collect();
    assert_eq!(
        ignored,
        [
            ("INDICES/.cache", "dotfile"),
            ("INDICES/NIFTY-50", "unknown_underlying"),
            ("INDICES/README", "not_a_day_file"),
            ("INDICES/nifty", "unknown_underlying"),
        ]
    );
}

#[test]
fn the_date_and_the_segment_come_from_the_name() {
    assert_eq!(
        parse_day_file_name("2026-08-31.bin.zst"),
        Some(DayFileName {
            date: date!(2026 - 08 - 31),
            segment: 1
        })
    );
    assert_eq!(
        parse_day_file_name("2026-08-31.p2.bin.zst"),
        Some(DayFileName {
            date: date!(2026 - 08 - 31),
            segment: 2
        })
    );
    assert_eq!(
        parse_day_file_name("2026-08-31.p10.bin.zst")
            .unwrap()
            .segment,
        10
    );
    for name in [
        "2026-08-31.bin",
        "2026-08-31.p0.bin.zst",
        "2026-08-31.p.bin.zst",
        "2026-08-31.px.bin.zst",
        "x2026-08-31.bin.zst",
        "2026-08-311.bin.zst",
        "",
    ] {
        assert_eq!(parse_day_file_name(name), None, "{name}");
    }
}

#[test]
fn one_day_is_found_by_its_underlying_and_date() {
    let root = fixtures().join("archive");
    let day = chain_day_files(&root, named("NIFTY"), date!(2026 - 08 - 31))
        .unwrap()
        .unwrap();
    assert_eq!(day.segments.len(), 2);
    assert_eq!(day.underlying, named("NIFTY"));
    let missing = chain_day_files(&root, named("NIFTY"), date!(2026 - 08 - 28)).unwrap();
    assert_eq!(missing, None);
    let no_folder = chain_day_files(&root, named("SENSEX"), date!(2026 - 08 - 31)).unwrap();
    assert_eq!(no_folder, None);
}

#[test]
fn an_archive_without_indices_has_no_listing() {
    let root = tempfile::tempdir().unwrap();
    assert!(list_chain_days(root.path(), None).is_err());
}
#[test]
fn a_matrix_folder_lists_its_days_with_their_segments_and_sets_dotfiles_apart() {
    let root = fixtures().join("matrix");
    let stocks = list_matrix_days(&root, MatrixKind::Stocks).unwrap();
    assert_eq!(stocks.days.len(), 1);
    let day = &stocks.days[0];
    assert_eq!(
        (day.kind, day.date),
        (MatrixKind::Stocks, date!(2026 - 10 - 29))
    );
    let segments: Vec<(&str, u32)> = day
        .segments
        .iter()
        .map(|s| (s.relative.as_str(), s.segment))
        .collect();
    assert_eq!(
        segments,
        [
            ("STOCKS/2026-10-29.bin.zst", 1),
            ("STOCKS/2026-10-29.p2.bin.zst", 2)
        ]
    );
    assert_eq!(
        stocks.ignored,
        [Ignored {
            relative: "STOCKS/.2026-10-29.bin.zst.q7w1.tmp".to_string(),
            reason: IgnoredReason::Dotfile,
        }]
    );
    let index = list_matrix_days(&root, MatrixKind::IndexFno).unwrap();
    assert_eq!(index.days.len(), 1);
    assert_eq!(
        index.days[0].segments[0].relative,
        "INDICES_FnO/2026-10-29.bin.zst"
    );
    assert!(index.ignored.is_empty());
    let chains = fixtures().join("archive");
    assert!(list_matrix_days(&chains, MatrixKind::Stocks).is_err());
    let folders: Vec<&str> = MatrixKind::ALL.iter().map(|kind| kind.folder()).collect();
    assert_eq!(folders, ["INDICES_FnO", "STOCKS"]);
}
