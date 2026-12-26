use super::tests::{LEAST, rows, what_if};
use super::*;
use crate::candles::support::copied;
use crate::whatif::quotes::tests::examples;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use time::macros::date;

#[test]
fn a_folder_that_is_not_there_or_cannot_be_listed_is_refused_by_its_name() {
    let rows = rows();
    let refused = |root: &Path| rows.read(root, Index::Nifty, LEAST).unwrap_err();
    let gone = Path::new("/no/such/candles");
    assert_eq!(
        refused(gone).to_string(),
        "--candles names no folder: /no/such/candles"
    );
    let root = copied(&what_if());
    let year = root.path().join("1MIN/CHAIN/NSE/NIFTY/2021");
    let allow = |mode| std::fs::set_permissions(&year, Permissions::from_mode(mode)).unwrap();
    allow(0o000);
    let refusal = refused(root.path()).to_string();
    allow(0o755);
    assert!(
        refusal.contains(&year.display().to_string()) && refusal.contains("cannot be listed"),
        "{refusal}"
    );
}

fn with_a_torn_frame(file: &Path) {
    let mut raw = zstd::decode_all(std::fs::File::open(file).unwrap()).unwrap();
    let frame = [1u32.to_le_bytes(), [7; 4]].concat();
    raw.extend((frame.len() as u32).to_le_bytes());
    raw.extend(frame);
    std::fs::write(file, zstd::encode_all(&raw[..], 3).unwrap()).unwrap();
}

#[test]
fn a_frame_the_reader_refuses_is_counted_by_its_reason() {
    let root = copied(&what_if());
    let of = |folder: &str| {
        let file = format!("1MIN/{folder}/2020/2020-12-29.bin.zst");
        root.path().join(file)
    };
    for folder in ["CHAIN/NSE/NIFTY", "INDEX/NSE/NIFTY", "INDEX/NSE/INDIAVIX"] {
        with_a_torn_frame(&of(folder));
    }
    let rows = rows();
    let held = rows.held(root.path(), Index::Nifty);
    let named = |reason: &str| (reason.to_string(), 1);
    let clock = ["index_frame_short_payload", "vix_frame_short_payload"];
    assert_eq!(held.clock_missed, Missed::from(clock.map(named)));
    let days = held.free_days().days;
    let judged = held.judged(&days[0]).unwrap();
    let chain = Missed::from([named("frame_short_payload")]);
    assert_eq!(judged.unread, chain);
    assert!(held.judged(&days[1]).unwrap().unread.is_empty());
}

#[test]
fn a_file_whose_name_is_no_day_s_is_counted() {
    let root = copied(&what_if());
    let rows = rows();
    let year = root.path().join("1MIN/CHAIN/NSE/NIFTY/2021");
    std::fs::write(year.join("notes.txt"), b"").unwrap();
    let held = rows.held(root.path(), Index::Nifty);
    assert_eq!(held.files_skipped, BTreeMap::from([("misnamed", 1)]));
    let archive = copied(&examples());
    let folder = archive.path().join("INDICES/NIFTY");
    std::fs::write(folder.join("2026-10-27.bin.zst.part-1"), b"").unwrap();
    let held = held.with_quotes(archive.path().to_path_buf()).unwrap();
    let both = [("misnamed", 1), ("not_a_day_file", 1)];
    assert_eq!(held.files_skipped, BTreeMap::from(both));
}

#[test]
fn a_day_removed_from_the_files_names_itself_and_whom_it_touches_and_leaves_the_others() {
    let root = copied(&what_if());
    let rows = rows();
    let read = |root: &Path| {
        let held = rows.held(root, Index::Nifty);
        let listing = held.free_days();
        let judged = listing.days.iter().map(|day| {
            let judged = held.judged(day);
            let read = judged.map(|judged| (judged.vix, judged.day.days_left));
            (Permit::date(day), read)
        });
        let judged: BTreeMap<Date, Result<(f64, usize), String>> = judged.collect();
        (judged, listing.left_out, held.clock_left_out)
    };
    let gone = date!(2020 - 12 - 30);
    let (whole, ..) = read(root.path());
    for folder in ["CHAIN/NSE/NIFTY", "INDEX/NSE/NIFTY", "INDEX/NSE/INDIAVIX"] {
        let file = format!("1MIN/{folder}/2020/{gone}.bin.zst");
        std::fs::remove_file(root.path().join(file)).unwrap();
    }
    let (without, left_out, clock) = read(root.path());
    let (before, after) = (date!(2020 - 12 - 29), date!(2020 - 12 - 31));
    assert!(left_out.contains(&(gone, NotListed::DayNotHeld)));
    assert!(left_out.contains(&(before, NotListed::PathNotHeld)));
    assert_eq!(without[&after], Err("evening_not_held".to_string()));
    for (date, reason) in [(gone, "day_not_held"), (after, "evening_not_held")] {
        assert!(clock.contains(&(date, reason.to_string())), "{clock:?}");
    }
    for (date, read) in &whole {
        let touched = [before, gone, after].contains(date);
        assert!(touched || without[date] == *read, "{date}");
    }
}
