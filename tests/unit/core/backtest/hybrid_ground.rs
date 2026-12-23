use super::tests::hybrid_fields;
use crate::archive::source::opens::{Count, take};
use crate::archive::support::fixtures;
use crate::backtest::candle::CandleRun;
use crate::backtest::candle_trials::{Told, run_trials_hybrid};
use crate::backtest::hybrid::{HybridRun, Prefer, run_hybrid};
use crate::backtest::input::{AdminRows, Extras, RunInput};
use crate::backtest::ohlc_support::{OhlcBench, candles};
use crate::backtest::support::{files_in, strategy};
use crate::backtest::trials::{Trial, trial_document};
use crate::calendar::days::index_days;
use crate::candles::delta::DeltaForm;
use crate::candles::iv::IvForm;
use crate::candles::path::PathOrder;
use crate::candles::support::candle_fixtures;
use crate::catalogue::build::{Inputs, Query, build_catalogue};
use crate::catalogue::object::Catalogue;
use crate::scan::support::scanned;
use crate::spec::document::Document;
use crate::spec::values::{ParamValue, ParamValues};
use crate::tables::RiskFreeRateRow;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use tempfile::{TempDir, tempdir};
use time::Date;
use time::macros::date;

pub(super) const FROM: Date = date!(2026 - 08 - 31);
pub(super) const TO: Date = date!(2026 - 10 - 30);

const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 55_000_000,
};

const CANDLE_DAYS: [(&str, &str); 6] = [
    ("PATH", "2026-08-31"),
    ("PATH", "2026-09-01"),
    ("PATH", "2026-09-02"),
    ("PATH", "2026-09-03"),
    ("HYBRID", "2026-10-16"),
    ("OHLC", "2026-10-29"),
];
const ARCHIVE_DAYS: [(&str, &str); 9] = [
    ("archive", "2026-09-01"),
    ("examples", "2026-10-19"),
    ("examples", "2026-10-20"),
    ("examples", "2026-10-21"),
    ("examples", "2026-10-22"),
    ("examples", "2026-10-23"),
    ("examples", "2026-10-26"),
    ("examples", "2026-10-28"),
    ("examples/matrix-runs/regular", "2026-10-30"),
];

pub(super) fn laid(from: &Path, root: &Path, file: &str) {
    let to = root.join(file);
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::copy(from.join(file), to).unwrap();
}

pub(super) type Bytes = Vec<(String, Vec<u8>)>;
pub(super) type Reads = BTreeMap<PathBuf, u32>;

pub(super) fn bytes_of(folder: &Path) -> Bytes {
    let mut files = files_in(folder);
    files.sort();
    files
        .into_iter()
        .map(|file| {
            let bytes = fs::read(folder.join(&file)).unwrap();
            (file, bytes)
        })
        .collect()
}

pub(super) fn decodes(read: BTreeMap<PathBuf, Count>) -> Reads {
    let counts = read
        .into_iter()
        .map(|(path, count)| (path, count.decodes()));
    counts.filter(|(_, decodes)| *decodes > 0).collect()
}

pub(super) fn picked(name: &str, values: &[&str]) -> Vec<ParamValues> {
    let number = |value: &&str| {
        let value = ParamValue::Number((*value).to_string());
        BTreeMap::from([(name.to_string(), value)])
    };
    values.iter().map(number).collect()
}

pub(super) fn folders(count: usize) -> Vec<TempDir> {
    (0..count).map(|_| tempdir().unwrap()).collect()
}

pub(super) fn trials<'a>(picks: &'a [ParamValues], folders: &'a [TempDir]) -> Vec<Trial<'a>> {
    let paired = picks.iter().zip(folders);
    paired
        .map(|(values, folder)| Trial {
            values,
            folder: folder.path(),
        })
        .collect()
}

pub(super) struct Ground {
    candles: TempDir,
    archive: TempDir,
    bench: OhlcBench,
}

pub(super) struct Swept {
    pub(super) folders: Vec<TempDir>,
    pub(super) read: Reads,
}

#[derive(Clone, Copy)]
pub(super) struct Asked<'a> {
    pub(super) document: &'a Document,
    pub(super) range: (Date, Date),
    pub(super) prefer: Prefer,
    pub(super) embargo: Option<usize>,
}

impl<'a> Asked<'a> {
    pub(super) fn of(document: &'a Document, prefer: Prefer) -> Self {
        Self {
            document,
            range: (FROM, TO),
            prefer,
            embargo: None,
        }
    }
}

impl Ground {
    pub(super) fn new() -> Self {
        let (candles, archive) = (tempdir().unwrap(), tempdir().unwrap());
        let mut bench = OhlcBench::new();
        bench.rates = vec![RATE];
        for (fixture, day) in CANDLE_DAYS {
            for part in ["CHAIN", "INDEX"] {
                let file = format!("1MIN/{part}/NSE/NIFTY/2026/{day}.bin.zst");
                laid(&candle_fixtures().join(fixture), candles.path(), &file);
            }
        }
        for (fixture, day) in ARCHIVE_DAYS {
            let file = format!("INDICES/NIFTY/{day}.bin.zst");
            laid(&fixtures().join(fixture), archive.path(), &file);
        }
        Self {
            candles,
            archive,
            bench,
        }
    }

    fn seconds(&self, (from, to): (Date, Date)) -> Catalogue {
        let days = index_days(self.archive.path()).unwrap();
        let (scans, matrix) = scanned(self.archive.path());
        let inputs = Inputs {
            days: &days,
            scans: &scans,
            matrix: &matrix,
            lot_sizes: &self.bench.lot_sizes,
            charges: &self.bench.charges,
            sessions: &self.bench.sessions,
        };
        let query = Query {
            from: Some(from),
            to: Some(to),
            include_untrusted_days: false,
        };
        build_catalogue(&inputs, &query, 0)
    }

    fn reads(&self) -> Reads {
        let mut read = decodes(take(self.candles.path()));
        read.extend(decodes(take(self.archive.path())));
        read
    }

    pub(super) fn walked<T>(
        &self,
        asked: Asked<'_>,
        folder: &Path,
        walk: impl FnOnce(&RunInput<'_>, &HybridRun<'_>, &Extras<'_>) -> T,
    ) -> (T, Reads) {
        let bench = &self.bench;
        let fields = hybrid_fields(asked.range.0, asked.range.1);
        let seconds = self.seconds(asked.range);
        let on_candles = bench.catalogue(self.candles.path(), &fields);
        let input = RunInput {
            document: asked.document,
            strategy: strategy(),
            fields,
            brokerage: None,
            archive: self.archive.path(),
            tables: AdminRows {
                sessions: &bench.sessions,
                lot_sizes: &bench.lot_sizes,
                charges: &bench.charges,
                holidays: &bench.holidays,
                ticks: &[],
            },
            catalogue: &seconds,
            folder,
            store: None,
        };
        let hybrid = HybridRun {
            candles: CandleRun {
                iv: Some(IvForm::Black76Frames),
                delta: DeltaForm::Black76,
                ..candles(self.candles.path(), PathOrder::Adverse)
            },
            candle_catalogue: &on_candles,
            prefer: asked.prefer,
        };
        let extras = Extras {
            risk_free_rates: &bench.rates,
            embargo: asked.embargo,
            ..Extras::default()
        };
        self.reads();
        let ran = walk(&input, &hybrid, &extras);
        (ran, self.reads())
    }

    pub(super) fn swept(&self, asked: Asked<'_>, picks: &[ParamValues], threads: usize) -> Swept {
        let folders = folders(picks.len());
        let scratch = tempdir().unwrap();
        let mut seen = Vec::new();
        let (result, read) = self.walked(asked, scratch.path(), |input, hybrid, extras| {
            let trials = trials(picks, &folders);
            let told: Told<'_> = (&mut |_| {}, &mut |index, _| seen.push(index));
            let quiet = AtomicBool::new(false);
            run_trials_hybrid(input, hybrid, extras, &trials, threads, told, &quiet)
        });
        result.unwrap();
        seen.sort_unstable();
        assert_eq!(seen, (0..picks.len()).collect::<Vec<_>>());
        Swept { folders, read }
    }

    pub(super) fn alone(&self, asked: Asked<'_>, values: &ParamValues) -> (TempDir, Reads) {
        let folder = tempdir().unwrap();
        let document = trial_document(asked.document, values).unwrap();
        let own = Asked {
            document: &document,
            ..asked
        };
        let (result, read) = self.walked(own, folder.path(), |input, hybrid, extras| {
            let quiet = AtomicBool::new(false);
            run_hybrid(input, hybrid, extras, &mut |_| {}, &quiet)
        });
        result.unwrap();
        (folder, read)
    }

    pub(super) fn each_equals_its_own_run(
        &self,
        document: &Document,
        picks: &[ParamValues],
    ) -> Vec<Bytes> {
        let mut every = Vec::new();
        for prefer in Prefer::ALL {
            let asked = Asked::of(document, prefer);
            let own: Vec<Bytes> = picks
                .iter()
                .map(|values| bytes_of(self.alone(asked, values).0.path()))
                .collect();
            for threads in [1, 3] {
                let swept = self.swept(asked, picks, threads);
                for ((values, folder), own) in picks.iter().zip(&swept.folders).zip(&own) {
                    let trial = bytes_of(folder.path());
                    assert!(trial.len() > 10, "{trial:?}");
                    assert!(trial == *own, "{prefer:?} {threads} {values:?}");
                }
            }
            every.extend(own);
        }
        every
    }
}
