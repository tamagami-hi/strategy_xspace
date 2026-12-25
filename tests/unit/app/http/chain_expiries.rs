use super::*;
use crate::catalogue::on_candle_files;
use ssp_core::candles::calendar::{chain_dates, index_days};
use ssp_core::catalogue::build::Query;
use ssp_core::catalogue::candles::CandleInputs;
use ssp_core::spec::document::Underlying;
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::SystemTime;
use time::macros::date;

const CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026";

fn run_chain(day: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/candles/RUN")
        .join(CHAIN)
        .join(format!("{day}.bin.zst"))
}

#[test]
fn an_expiry_read_once_is_kept_and_a_refused_header_is_read_again() {
    let root = tempfile::tempdir().unwrap();
    let year = root.path().join(CHAIN);
    fs::create_dir_all(&year).unwrap();
    for day in ["2026-07-27", "2026-07-28"] {
        fs::copy(run_chain(day), year.join(format!("{day}.bin.zst"))).unwrap();
    }
    fs::write(year.join("2026-07-29.bin.zst"), b"not yet written").unwrap();
    let days = chain_dates(&index_days(root.path(), "NIFTY").unwrap().days);
    let kept = ChainExpiries::default();
    let first = kept.of(root.path(), UnderlyingKind::Index, "NIFTY", &days);
    let read = BTreeMap::from([
        (date!(2026 - 07 - 27), date!(2026 - 07 - 28)),
        (date!(2026 - 07 - 28), date!(2026 - 07 - 28)),
    ]);
    assert_eq!(first, read);
    reads::take(root.path());
    fs::remove_file(year.join("2026-07-27.bin.zst")).unwrap();
    fs::copy(run_chain("2026-07-29"), year.join("2026-07-29.bin.zst")).unwrap();
    let again = kept.of(root.path(), UnderlyingKind::Index, "NIFTY", &days);
    let expected = BTreeMap::from([
        (date!(2026 - 07 - 28), date!(2026 - 07 - 28)),
        (date!(2026 - 07 - 29), date!(2026 - 08 - 04)),
    ]);
    assert_eq!(again, expected, "a day whose file is gone names no expiry");
    assert_eq!(reads::take(root.path()), ["2026-07-29"]);
}

#[test]
fn a_rewritten_chain_file_is_read_again() {
    let root = tempfile::tempdir().unwrap();
    let year = root.path().join(CHAIN);
    fs::create_dir_all(&year).unwrap();
    let file = year.join("2026-07-27.bin.zst");
    fs::copy(run_chain("2026-07-27"), &file).unwrap();
    let relative = Path::new(CHAIN).join("2026-07-27.bin.zst");
    let place = Place::of_relative(&relative).unwrap();
    let kept = ChainExpiries::default();
    let read = Some(date!(2026 - 07 - 28));
    assert_eq!(kept.expiry(root.path(), &place), read);
    fs::write(&file, b"rewritten by a top-up").unwrap();
    assert_eq!(kept.expiry(root.path(), &place), None);
    fs::copy(run_chain("2026-07-27"), &file).unwrap();
    assert_eq!(kept.expiry(root.path(), &place), read);
}

#[test]
fn the_futures_a_day_s_file_lists_are_read_once_until_the_file_changes() {
    const FUTURES: &str = "1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst";
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join(FUTURES);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let held = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/SIDS");
    fs::copy(held.join(FUTURES), &file).unwrap();
    let place = Place::of_relative(Path::new(FUTURES)).unwrap();
    let kept = ChainExpiries::default();
    let listed = ReadExpiry.futures(root.path(), &place);
    assert_eq!(listed.as_ref().unwrap()[0], date!(2026 - 11 - 24));
    reads::take(root.path());
    for reads_made in [vec!["2026-10-29"], vec![]] {
        assert_eq!(kept.futures(root.path(), &place), listed);
        assert_eq!(reads::take(root.path()), reads_made);
    }
    fs::write(&file, b"rewritten by a top-up").unwrap();
    assert_eq!(kept.futures(root.path(), &place), None);
    fs::remove_file(&file).unwrap();
    assert_eq!(kept.futures(root.path(), &place), None);
}

fn week() -> (tempfile::TempDir, Vec<Date>) {
    let root = tempfile::tempdir().unwrap();
    let year = root.path().join(CHAIN);
    fs::create_dir_all(&year).unwrap();
    for day in ["2026-07-27", "2026-07-28", "2026-07-29"] {
        fs::copy(run_chain(day), year.join(format!("{day}.bin.zst"))).unwrap();
    }
    let days = chain_dates(&index_days(root.path(), "NIFTY").unwrap().days);
    (root, days)
}

fn nifty(kept: &ChainExpiries, root: &Path, days: &[Date]) -> BTreeMap<Date, Date> {
    kept.of(root, UnderlyingKind::Index, "NIFTY", days)
}

#[test]
fn a_second_start_opens_only_the_files_that_are_new_or_changed() {
    let (root, days) = week();
    let data = tempfile::tempdir().unwrap();
    let start = || ChainExpiries::kept_in(Some(data.path()));
    let first = nifty(&start(), root.path(), &days);
    assert_eq!(first.len(), 3);
    assert_eq!(
        reads::take(root.path()),
        ["2026-07-27", "2026-07-28", "2026-07-29"]
    );
    assert_eq!(nifty(&start(), root.path(), &days), first);
    assert!(reads::take(root.path()).is_empty());
    let year = root.path().join(CHAIN);
    let changed = fs::File::options()
        .write(true)
        .open(year.join("2026-07-28.bin.zst"))
        .unwrap();
    changed.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    fs::copy(run_chain("2026-07-30"), year.join("2026-07-30.bin.zst")).unwrap();
    let days = chain_dates(&index_days(root.path(), "NIFTY").unwrap().days);
    let after = nifty(&start(), root.path(), &days);
    assert_eq!(after.len(), 4);
    assert_eq!(reads::take(root.path()), ["2026-07-28", "2026-07-30"]);
    assert_eq!(nifty(&start(), root.path(), &days), after);
    assert!(reads::take(root.path()).is_empty());
}

#[test]
fn the_scan_reads_every_index_once_and_a_day_list_then_reads_none() {
    let (root, days) = week();
    let data = tempfile::tempdir().unwrap();
    ChainExpiries::kept_in(Some(data.path())).read_indices(root.path(), || true);
    assert!(reads::take(root.path()).is_empty());
    ChainExpiries::kept_in(Some(data.path())).read_indices(root.path(), || false);
    assert_eq!(reads::take(root.path()).len(), 3);
    let start = ChainExpiries::kept_in(Some(data.path()));
    assert_eq!(nifty(&start, root.path(), &days).len(), 3);
    assert!(reads::take(root.path()).is_empty());
}

#[test]
fn a_run_s_catalogue_reads_what_the_last_start_kept() {
    let (root, days) = week();
    let data = tempfile::tempdir().unwrap();
    nifty(
        &ChainExpiries::kept_in(Some(data.path())),
        root.path(),
        &days,
    );
    reads::take(root.path());
    let place = Place::of_relative(&Path::new(CHAIN).join("2026-07-29.bin.zst")).unwrap();
    let start = ChainExpiries::kept_in(Some(data.path()));
    assert_eq!(
        start.expiry(root.path(), &place),
        Some(date!(2026 - 08 - 04))
    );
    assert!(reads::take(root.path()).is_empty());
}

#[test]
fn the_scan_stops_at_the_next_file_and_lets_a_day_list_in_between_two() {
    let (root, days) = week();
    let data = tempfile::tempdir().unwrap();
    let asked = Cell::new(0);
    let after_one = || {
        asked.set(asked.get() + 1);
        asked.get() > 2
    };
    ChainExpiries::kept_in(Some(data.path())).read_indices(root.path(), after_one);
    let read = reads::take(root.path());
    assert!(read.len() < 3, "asked {} times: {read:?}", asked.get());
    let kept = ChainExpiries::kept_in(Some(data.path()));
    let listed = RefCell::new(None);
    let calls = Cell::new(0);
    kept.read_indices(root.path(), || {
        calls.set(calls.get() + 1);
        if calls.get() == 2 {
            *listed.borrow_mut() = Some(nifty(&kept, root.path(), &days));
        }
        false
    });
    assert_eq!(listed.take().map(|found| found.len()), Some(3));
    let again = reads::take(root.path());
    assert_eq!(read.len() + again.len(), 3, "{read:?} then {again:?}");
}

#[test]
fn a_day_whose_file_is_gone_leaves_the_kept_file_too() {
    let (root, days) = week();
    let data = tempfile::tempdir().unwrap();
    let start = || ChainExpiries::kept_in(Some(data.path()));
    nifty(&start(), root.path(), &days);
    let year = root.path().join(CHAIN);
    fs::remove_file(year.join("2026-07-27.bin.zst")).unwrap();
    let kept = start();
    let gone = Path::new(CHAIN).join("2026-07-27.bin.zst");
    let place = Place::of_relative(&gone).unwrap();
    assert_eq!(kept.expiry(root.path(), &place), None);
    fs::copy(run_chain("2026-07-30"), year.join("2026-07-30.bin.zst")).unwrap();
    let days = chain_dates(&index_days(root.path(), "NIFTY").unwrap().days);
    assert_eq!(nifty(&start(), root.path(), &days).len(), 3);
    let file = data.path().join(KEPT_FOLDER).join("1MIN/NSE/NIFTY.json");
    let held = fs::read_to_string(file).unwrap();
    assert!(!held.contains("2026-07-27"), "{held}");
    assert!(held.contains("2026-07-30"), "{held}");
}

#[test]
fn a_run_s_catalogue_keeps_what_it_read_for_the_next_start() {
    let (root, _) = week();
    let data = tempfile::tempdir().unwrap();
    let catalogue = || {
        let kept = ChainExpiries::kept_in(Some(data.path()));
        let inputs = CandleInputs {
            root: root.path(),
            timeframe: Timeframe::MINUTE,
            lot_sizes: &[],
            charges: &[],
            sessions: &[],
            expiries: &kept,
        };
        let traded = Underlying::Index {
            name: "NIFTY".to_string(),
        };
        on_candle_files(&inputs, &traded, &Query::default(), 0).unwrap()
    };
    let first = catalogue();
    assert_eq!(reads::take(root.path()).len(), 3);
    assert_eq!(catalogue(), first);
    assert!(reads::take(root.path()).is_empty());
}

struct Said(Arc<Mutex<Vec<u8>>>);

impl Write for Said {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        locked(&self.0).extend_from_slice(line);
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn warnings(work: impl FnOnce()) -> String {
    let said = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&said);
    let writer = move || Said(Arc::clone(&kept));
    let subscriber = tracing_subscriber::fmt().with_writer(writer).finish();
    tracing::subscriber::with_default(subscriber, work);
    let said = locked(&said).clone();
    String::from_utf8(said).unwrap()
}

#[test]
fn expiries_that_cannot_be_kept_are_answered_said_once_and_left_alone_for_a_while() {
    let (root, days) = week();
    let data = tempfile::tempdir().unwrap();
    let folder = data.path().join(KEPT_FOLDER);
    fs::write(&folder, b"a file where the folder goes").unwrap();
    let start = || ChainExpiries::kept_in(Some(data.path()));
    let kept = start();
    let said = warnings(|| {
        for _ in 0..3 {
            assert_eq!(nifty(&kept, root.path(), &days).len(), 3);
        }
    });
    assert_eq!(said.matches("is not written").count(), 1, "{said}");
    assert_eq!(reads::take(root.path()).len(), 3);
    fs::remove_file(&folder).unwrap();
    assert_eq!(nifty(&kept, root.path(), &days).len(), 3);
    assert!(!folder.exists(), "the folder is tried again only later");
    assert_eq!(nifty(&start(), root.path(), &days).len(), 3);
    assert_eq!(
        reads::take(root.path()).len(),
        3,
        "the next start reads again"
    );
    assert!(folder.exists());
}
