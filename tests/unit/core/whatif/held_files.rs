use super::tests::{LEAST, rows, what_if};
use super::*;
use crate::archive::source::opens;
use crate::candles::support::copied;
use crate::whatif::quotes::tests::examples;
use crate::whatif::spot::MINUTE;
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

#[test]
fn banknifty_reads_its_own_minutes_and_chains_alone_and_none_of_a_locked_day() {
    let root = copied(&what_if());
    let rows = rows();
    let held = rows.held(root.path(), Index::Banknifty);
    let listing = held.free_days();
    let expected = [
        (date!(2020 - 12 - 30), 1),
        (date!(2020 - 12 - 31), 0),
        (date!(2021 - 01 - 06), 1),
        (date!(2021 - 01 - 07), 0),
    ];
    let days = listing.days.iter().map(FreeDay::day);
    assert!(days.map(|day| (day.date, day.days_left)).eq(expected));
    assert_eq!(held.days_of_the_clock(), 12, "the first has no evening");
    let bank = held.judged(&listing.days[0]).unwrap();
    let read = opens::take(root.path());
    let of = |part: &str| {
        let read = read.keys().map(|path| path.to_string_lossy());
        read.filter(|path| path.contains(part)).count()
    };
    assert_eq!((of("/2024-"), of("/NIFTY/")), (0, 0), "{read:?}");
    assert_eq!((of("INDEX/NSE/BANKNIFTY/"), of("/INDIAVIX/")), (13, 13));
    let nifty = rows.held(&what_if(), Index::Nifty);
    let day = nifty.free_days().days[1];
    assert_eq!(day.day(), &bank.day);
    let nifty = nifty.judged(&day).unwrap();
    let [of_bank, of_nifty] = [&bank, &nifty].map(|day| {
        let hour = |from: u64| {
            let from = day.hours.open + from * MINUTE;
            day.clock().between(from, from + 3_600)
        };
        [hour(100), hour(200)]
    });
    assert!(of_bank[1] > 3.0 * of_bank[0], "{of_bank:?}");
    assert!(of_nifty[0] > 3.0 * of_nifty[1], "{of_nifty:?}");
}

#[test]
fn a_market_is_read_on_every_day_alike_as_if_no_memory_had_been_tried() {
    let rows = rows();
    let choosing = LeastDays { scored: 3, ..LEAST };
    let held = rows.read(&what_if(), Index::Nifty, choosing).unwrap();
    let told = |held: &Held<'_>| {
        let years = held.memories_of_the_clock().into_iter();
        let years = years.map(|year| (year.days_scored, year.mean_misses.len()));
        let days = held.free_days().days;
        let clock = held.judged(&days[5]).unwrap().clock().clone();
        (years.collect::<Vec<_>>(), clock)
    };
    let (tried, _) = told(&held);
    assert!(
        tried
            .iter()
            .any(|(scored, tried)| (*scored, *tried) == (9, 6))
    );
    let never = LeastDays {
        scored: usize::MAX,
        ..LEAST
    };
    let never = rows.read(&what_if(), Index::Nifty, never).unwrap();
    assert_eq!(told(&held.on_every_day_alike()), told(&never));
}

#[test]
fn finnifty_ticks_by_its_own_minutes_counts_to_its_own_expiry_and_opens_no_locked_day() {
    let root = copied(&crate::candles::support::candle_fixtures().join("LAID"));
    let days = crate::candles::calendar::index_days(root.path(), "FINNIFTY").unwrap();
    let dates: Vec<Date> = days.days.iter().map(|day| day.date).collect();
    let holidays = crate::whatif::days::tests::closed(&dates);
    let rows = rows();
    let tables = Tables {
        holidays: &holidays,
        ..rows.tables()
    };
    let path = root.path().to_path_buf();
    let held = Held::read(path, Index::Finnifty, tables, LEAST, 1).unwrap();
    let listing = held.free_days();
    let left = listing.days.iter().map(FreeDay::day);
    let left: Vec<(Date, usize)> = left.map(|day| (day.date, day.days_left)).collect();
    let expected = [
        (date!(2022 - 10 - 17), 1),
        (date!(2022 - 10 - 18), 0),
        (date!(2022 - 10 - 31), 1),
        (date!(2022 - 11 - 01), 0),
    ];
    assert_eq!(left, expected);
    let nifty = held.expiries_of(Index::Nifty, &listing.days);
    let thursday = date!(2022 - 11 - 03);
    let both = [date!(2022 - 10 - 31), date!(2022 - 11 - 01)];
    assert_eq!(nifty, both.map(|date| (date, thursday)).into());
    for day in &listing.days {
        assert_eq!(held.stands(day), Ok(()));
    }
    assert!(held.expiries_of(Index::Sensex, &listing.days).is_empty());
    let counted = opens::take(root.path());
    let of = |part: &str| {
        let read = counted.iter();
        let read = read.map(|(path, count)| (path.to_string_lossy(), count.decodes()));
        let read = read.filter(|(path, _)| path.contains(part));
        read.map(|(_, decodes)| decodes).collect::<Vec<u32>>()
    };
    assert_eq!(of("INDEX/NSE/FINNIFTY/").len(), 15);
    assert_eq!(of("CHAIN/"), [0; 8], "expiries, and no price yet");
    assert!(of("/2024-").is_empty() && of("/BSE/").is_empty());
    let clock = held.judged(&listing.days[3]).unwrap();
    let hour = |from: u64| {
        let from = clock.hours.open + from * MINUTE;
        clock.clock().between(from, from + 3_600)
    };
    assert!(hour(200) > 3.0 * hour(100), "its own quick hour");
    held.inputs(&listing.days);
    let read = opens::take(root.path());
    let is_locked = |path: &PathBuf| path.to_string_lossy().contains("/2024-");
    assert!(!read.is_empty() && !read.keys().any(is_locked));
}
