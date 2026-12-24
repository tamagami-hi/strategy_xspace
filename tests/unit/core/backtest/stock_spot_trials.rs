use crate::archive::source::opens::take;
use crate::backtest::candle_run::refused;
use crate::backtest::candle_walk::walk_groups;
use crate::backtest::input::{AdminRows, Extras, RunInput};
use crate::backtest::ohlc_stock_support::{
    DAY, future, run_document_in, sids, stock_bench, stock_catalogue_of,
};
use crate::backtest::ohlc_support::{SLIPPAGE, candles, ohlc_fields, on_a_stock};
use crate::backtest::support::{files_in, read_only, strategy};
use crate::backtest::trials::Trial;
use crate::candles::path::PathOrder;
use crate::candles::support::copied;
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::values::ParamValues;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::{TempDir, tempdir};

const EQUITY: &str = "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst";
const FUTURES: &str = "1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst";

fn on_the_underlying(paise: i64) -> Value {
    let mut leg = future();
    leg["risk"]["stop_loss"] = json!({ "type": "underlying", "value_paise": paise });
    on_a_stock("M&M", json!([leg]))
}

fn on_its_own_price() -> Value {
    let mut leg = future();
    leg["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 9_000 });
    on_a_stock("M&M", json!([leg]))
}

type Swept = (Vec<TempDir>, BTreeMap<String, u32>);

fn swept(specs: &[Value], threads: usize) -> Swept {
    swept_on(copied(&sids()).path(), specs, threads)
}

pub(in crate::backtest) fn swept_on(root: &Path, specs: &[Value], threads: usize) -> Swept {
    let bench = stock_bench();
    let fields = ohlc_fields(DAY, DAY);
    let catalogue = stock_catalogue_of("M&M", &bench, root, &fields);
    let on = candles(root, PathOrder::Adverse);
    let scratch = tempdir().unwrap();
    let documents: Vec<Document> = specs.iter().map(read_only).collect();
    let input = |document| RunInput {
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
        folder: scratch.path(),
        store: None,
    };
    let checked: Vec<Document> = documents
        .iter()
        .map(|document| refused(&input(document), &on, Extras::default().accepted).unwrap())
        .collect();
    let folders: Vec<TempDir> = specs.iter().map(|_| tempdir().unwrap()).collect();
    let none = ParamValues::new();
    let trials: Vec<Trial<'_>> = folders
        .iter()
        .map(|folder| Trial {
            values: &none,
            folder: folder.path(),
        })
        .collect();
    let extras = Extras {
        risk_free_rates: &bench.rates,
        ..Extras::default()
    };
    take(root);
    walk_groups(
        &input(&documents[0]),
        &on,
        &extras,
        (&checked, &trials),
        threads,
        (&mut |_| {}, &mut |_, _| {}),
        &AtomicBool::new(false),
    )
    .unwrap();
    let read = take(root).into_iter();
    let read = read.map(|(file, count)| (file.display().to_string(), count.decodes()));
    (folders, read.collect())
}

fn alone(spec: &Value) -> TempDir {
    let asked = (ohlc_fields(DAY, DAY), SLIPPAGE);
    let (folder, result) = run_document_in(&sids(), &stock_bench(), ("M&M", spec.clone()), asked);
    result.unwrap();
    folder
}

fn bytes_of(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let files = files_in(folder).into_iter();
    files
        .map(|file| (file.clone(), std::fs::read(folder.join(file)).unwrap()))
        .collect()
}

#[test]
fn a_swept_future_reading_the_stock_s_spot_shares_its_cash_file_and_one_beside_it_never_opens_it() {
    let reads = [on_the_underlying(9_000), on_the_underlying(8_000)];
    let plain = on_its_own_price();
    for threads in [1, 3] {
        let (_folders, read) = swept(std::slice::from_ref(&plain), threads);
        assert_eq!(read.get(EQUITY), None, "{read:?}");
        let specs = [reads[0].clone(), plain.clone(), reads[1].clone()];
        let (folders, read) = swept(&specs, threads);
        assert_eq!(read.get(EQUITY), Some(&1), "{read:?}");
        assert_eq!(read.get(FUTURES), Some(&2), "{read:?}");
        for (folder, spec) in folders.iter().zip(&specs) {
            let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
            assert!(!fills.is_empty());
            assert!(bytes_of(folder.path()) == bytes_of(alone(spec).path()));
        }
    }
}
