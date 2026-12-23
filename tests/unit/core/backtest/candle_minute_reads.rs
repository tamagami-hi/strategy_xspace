use super::{Told, run_trials_on_candles};
use crate::archive::source::opens::take;
use crate::backtest::candle_run::run_on_candles;
use crate::backtest::input::{AdminRows, Extras, RunInput};
use crate::backtest::ohlc_support::{
    FRIDAY, MONDAY, OhlcBench, THURSDAY, WEDNESDAY, candles, entering_on, ohlc_fields, run_week,
};
use crate::backtest::support::{files_in, read_only, session, strategy};
use crate::backtest::trials::{Trial, trial_document};
use crate::candles::path::PathOrder;
use crate::candles::support::copied;
use crate::clock::unix_second;
use crate::exchange::Exchange;
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::values::{ParamValue, ParamValues};
use crate::tables::SessionRow;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::{TempDir, tempdir};
use time::Date;
use time::macros::time;

const CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026";
const DATA_TAG: [u8; 4] = [1, 0, 0, 0];
const AFTER_THE_SHORT_CLOSE: u64 = 200;

type Range = (Date, Date);
type Bytes = Vec<(String, Vec<u8>)>;

fn bytes_of(folder: &Path) -> Bytes {
    let named = files_in(folder).into_iter().map(|file| {
        let bytes = fs::read(folder.join(&file)).unwrap();
        (file, bytes)
    });
    named.collect()
}

fn without_a_minute(root: &Path, day: Date, minute: u64) {
    let file = root.join(CHAIN).join(format!("{day}.bin.zst"));
    let raw = zstd::decode_all(File::open(&file).unwrap()).unwrap();
    let gone = (unix_second(day, time!(09:15)) + minute * 60) * 1_000;
    let (mut rest, mut kept) = (&raw[..], Vec::new());
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let (record, after) = after.split_at(u32::from_le_bytes(*length) as usize);
        let is_gone = record[..4] == DATA_TAG && record[4..12] == gone.to_le_bytes();
        if !is_gone {
            kept.extend(length);
            kept.extend(record);
        }
        rest = after;
    }
    assert!(kept.len() < raw.len(), "{day} holds minute {minute}");
    fs::write(file, zstd::encode_all(&kept[..], 3).unwrap()).unwrap();
}

struct Week {
    root: TempDir,
    bench: OhlcBench,
}

fn picked(days: &[&str]) -> Vec<ParamValues> {
    let value = |days: &&str| {
        let days = ParamValue::Number((*days).to_string());
        BTreeMap::from([("days".to_string(), days)])
    };
    days.iter().map(value).collect()
}

fn swept() -> Document {
    let mut spec = entering_on(r#"spike("spot", 5m, param("days"), 5m).up >= 1"#);
    spec["parameters"] = json!({
        "days": { "value": 1, "sweep": { "from": 1, "to": 3, "step": 1 } }
    });
    read_only(&spec)
}

impl Week {
    fn short_on_thursday_after_two_days_with_a_gap() -> Self {
        let root = copied(&run_week());
        for day in [MONDAY.next_day().unwrap(), WEDNESDAY] {
            without_a_minute(root.path(), day, AFTER_THE_SHORT_CLOSE);
        }
        let mut bench = OhlcBench::new();
        bench.sessions.push(SessionRow {
            on_date: Some(THURSDAY),
            ..session(7, Exchange::Nse, time!(12:15), THURSDAY)
        });
        Self { root, bench }
    }

    fn walked<T>(
        &self,
        (document, range): (&Document, Range),
        folder: &Path,
        walk: impl FnOnce(&RunInput<'_>) -> T,
    ) -> T {
        let bench = &self.bench;
        let fields = ohlc_fields(range.0, range.1);
        let catalogue = bench.catalogue(self.root.path(), &fields);
        take(self.root.path());
        walk(&RunInput {
            document,
            strategy: strategy(),
            fields,
            brokerage: None,
            archive: &bench.archive,
            tables: AdminRows {
                sessions: &bench.sessions,
                lot_sizes: &bench.lot_sizes,
                charges: &bench.charges,
                holidays: &bench.holidays,
                ticks: &[],
            },
            catalogue: &catalogue,
            folder,
            store: None,
        })
    }

    fn trials(
        &self,
        days: &[&str],
        range: Range,
        (embargo, threads): (Option<usize>, usize),
    ) -> Vec<TempDir> {
        let picks = picked(days);
        let folders: Vec<TempDir> = picks.iter().map(|_| tempdir().unwrap()).collect();
        let paired = picks.iter().zip(&folders);
        let trials: Vec<Trial<'_>> = paired
            .map(|(values, folder)| Trial {
                values,
                folder: folder.path(),
            })
            .collect();
        let scratch = tempdir().unwrap();
        self.walked((&swept(), range), scratch.path(), |input| {
            let on = candles(self.root.path(), PathOrder::Adverse);
            let extras = Extras {
                embargo,
                ..Extras::default()
            };
            let told: Told<'_> = (&mut |_| {}, &mut |_, _| {});
            let quiet = AtomicBool::new(false);
            run_trials_on_candles(input, &on, &extras, &trials, threads, told, &quiet).unwrap();
        });
        folders
    }

    fn alone(&self, days: &str, range: Range) -> TempDir {
        let document = trial_document(&swept(), &picked(&[days])[0]).unwrap();
        let folder = tempdir().unwrap();
        self.walked((&document, range), folder.path(), |input| {
            let on = candles(self.root.path(), PathOrder::Adverse);
            let quiet = AtomicBool::new(false);
            run_on_candles(input, &on, &Extras::default(), &mut |_| {}, &quiet).unwrap();
        });
        folder
    }
}

fn filled_on(folder: &Path, date: Date) -> usize {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    fills.iter().filter(|fill| fill.date == date).count()
}

#[test]
fn a_trial_s_spike_learns_from_the_days_its_own_run_reads_whatever_the_others_read() {
    let week = Week::short_on_thursday_after_two_days_with_a_gap();
    let range = (THURSDAY, FRIDAY);
    let own = BTreeMap::from(["1", "2", "3"].map(|days| (days, week.alone(days, range))));
    let on_friday = ["1", "2", "3"].map(|days| filled_on(own[days].path(), FRIDAY) > 0);
    assert_eq!(on_friday, [true, false, false]);
    for days in [
        &["2"][..],
        &["3"],
        &["2", "3"],
        &["3", "2"],
        &["1", "2", "3"],
    ] {
        for threads in [1, 3] {
            let folders = week.trials(days, range, (None, threads));
            for (one, folder) in days.iter().zip(&folders) {
                assert!(
                    bytes_of(folder.path()) == bytes_of(own[one].path()),
                    "{one} of {days:?} on {threads} threads"
                );
            }
        }
    }
}

#[test]
fn a_walk_forward_s_window_that_opens_on_a_short_session_equals_each_trial_s_own() {
    let week = Week::short_on_thursday_after_two_days_with_a_gap();
    for range in [(WEDNESDAY, THURSDAY), (THURSDAY, FRIDAY)] {
        for embargo in [0, 1] {
            let together = week.trials(&["2", "3"], range, (Some(embargo), 2));
            for (days, folder) in ["2", "3"].iter().zip(&together) {
                let own = week.trials(&[days], range, (Some(embargo), 1));
                assert!(
                    bytes_of(folder.path()) == bytes_of(own[0].path()),
                    "{days} over {range:?} with embargo {embargo}"
                );
            }
        }
    }
}

#[test]
fn a_sweep_over_a_spike_s_days_surveys_and_walks_each_run_day_once_a_value() {
    let week = Week::short_on_thursday_after_two_days_with_a_gap();
    for (days, decodes) in [(&["3", "3", "3"][..], 2), (&["1", "2", "3"], 6)] {
        week.trials(days, (THURSDAY, FRIDAY), (None, 3));
        let read = take(week.root.path());
        for day in [THURSDAY, FRIDAY] {
            let file = Path::new(CHAIN).join(format!("{day}.bin.zst"));
            let found = read.get(&file).map(|count| count.decodes());
            assert_eq!(found, Some(decodes), "{day} for {days:?}");
        }
    }
}
