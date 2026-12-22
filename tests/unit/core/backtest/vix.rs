use super::*;
use crate::archive::source::opens::{Count, take};
use crate::archive::support::fixtures;
use crate::backtest::input::Extras;
use crate::backtest::run::run_with;
use crate::backtest::support::{Bench, fields, future_reading};
use crate::candles::support::copied;
use crate::clock::Opens;
use crate::clock::unix_second;
use crate::results::daily::{DAILY_FILE, DailyRow};
use crate::results::table::read_table;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Expected};
use crate::store::transcode::Job;
use crate::store::transcode_day::transcode_day;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 10 - 29);
const BIG: usize = 64 * 1024 * 1024;
const NIFTY_DAY: &str = "INDICES/NIFTY/2026-10-29.bin.zst";

fn archive_of_the_day() -> tempfile::TempDir {
    let archive = tempfile::tempdir().unwrap();
    for (from, relative) in [
        (fixtures().join("archive").join(NIFTY_DAY), NIFTY_DAY),
        (
            fixtures().join("sensex/INDICES/SENSEX/2026-10-29.bin.zst"),
            "INDICES/SENSEX/2026-10-29.bin.zst",
        ),
    ] {
        let path = archive.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(from, path).unwrap();
    }
    archive
}

fn stored(archive: &Path) -> tempfile::TempDir {
    let cache = tempfile::tempdir().unwrap();
    let build = Build::begin(cache.path(), archive, DAY, "vix", LIMIT).unwrap();
    let job = Job {
        build: &build,
        encoding: Encoding {
            capacity: 1024,
            orientation: Orientation::SecurityMajor,
            codec: Codec::ZstdLevel1,
        },
        limit: BIG,
        stop: &|| false,
    };
    transcode_day(
        &job,
        &crate::scan::support::scan_index(archive),
        1_793_245_600_000,
        Expected::Absent,
    )
    .unwrap();
    cache
}

fn unreadable_with_its_size_and_time(path: &Path) {
    let modified = fs::metadata(path).unwrap().modified().unwrap();
    let mut bytes = fs::read(path).unwrap();
    let middle = bytes.len() / 2;
    for byte in &mut bytes[middle - 64..middle + 64] {
        *byte ^= 0x5a;
    }
    fs::write(path, &bytes).unwrap();
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(modified).unwrap();
}

fn first_vix(source: &mut VixSource) -> Option<i64> {
    let stop = AtomicBool::new(false);
    match source.next_sources(None, &stop) {
        Ok(VixDay::Chain(day)) => day.vix(0),
        _ => None,
    }
}

#[test]
fn another_underlyings_vix_is_read_from_the_store_when_it_holds_the_day() {
    let archive = archive_of_the_day();
    let cache = stored(archive.path());
    let store = StoreAccess {
        cache: cache.path().to_path_buf(),
        limit: BIG,
        allow_untrusted: false,
    };
    let nifty = DaySource {
        archive: archive.path().to_path_buf(),
        underlying: Underlying::from_name("NIFTY").unwrap(),
        columns: Vec::new(),
        day_budget_bytes: DAY_BUDGET_BYTES,
    };
    let expected = nifty.open(DAY).unwrap().vix(0);
    assert!(expected.is_some());
    unreadable_with_its_size_and_time(&archive.path().join(NIFTY_DAY));
    assert!(nifty.open(DAY).is_err());
    let from_archive = VixSource::new(archive.path(), None, "SENSEX", None, &[DAY], true);
    let from_store = VixSource::new(archive.path(), Some(&store), "SENSEX", None, &[DAY], true);
    assert_eq!(first_vix(&mut { from_archive }), None);
    assert_eq!(first_vix(&mut { from_store }), expected);
}

const REGULAR: &str = "examples/matrix-runs/regular";
const NIFTY_DAYS: [(Date, &str); 2] = [
    (date!(2026 - 10 - 29), "INDICES/NIFTY/2026-10-29.bin.zst"),
    (date!(2026 - 10 - 30), "INDICES/NIFTY/2026-10-30.bin.zst"),
];

fn regular_run() -> (Bench, tempfile::TempDir, BTreeMap<PathBuf, Count>) {
    let bench = Bench::written(copied(&fixtures().join(REGULAR))).with_nifty_futures();
    let document = future_reading("spot > 0");
    let fields = fields(NIFTY_DAYS[0].0, NIFTY_DAYS[1].0);
    let catalogue = bench.catalogue(&fields);
    let folder = tempfile::tempdir().unwrap();
    take(&bench.archive);
    let input = bench.input(&document, fields, &catalogue, folder.path());
    run_with(
        &input,
        &Extras::default(),
        &mut |_| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    let counts = take(&bench.archive);
    (bench, folder, counts)
}

#[test]
fn a_nifty_strategy_that_needs_its_chain_without_options_decodes_the_nifty_day_once() {
    let (_bench, _folder, counts) = regular_run();
    for (_, day) in NIFTY_DAYS {
        let decodes = counts.get(Path::new(day)).map(Count::decodes);
        assert_eq!(decodes, Some(1), "{day}: {counts:?}");
    }
}

#[test]
fn its_daily_vix_is_the_vix_of_the_nifty_day_opened_alone() {
    let (bench, folder, _) = regular_run();
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    assert_eq!(days.len(), NIFTY_DAYS.len());
    for (row, (date, _)) in days.iter().zip(NIFTY_DAYS) {
        let alone = DaySource {
            archive: bench.archive.clone(),
            underlying: Underlying::from_name("NIFTY").unwrap(),
            columns: Vec::new(),
            day_budget_bytes: DAY_BUDGET_BYTES,
        };
        let vix = VixDay::Chain(Arc::new(alone.open(date).unwrap()));
        let open = vix
            .first_from(unix_second(date, time!(09:15)))
            .and_then(|(_, v)| v);
        assert!(open.is_some());
        assert_eq!(row.vix_open, open, "{date}");
        assert_eq!(
            row.vix_close,
            vix.last_before(unix_second(date, time!(15:40))),
            "{date}"
        );
    }
}
