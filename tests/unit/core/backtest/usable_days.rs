use crate::archive::layout::{Underlying, list_chain_days};
use crate::backtest::expressions::chain_dates;
use crate::backtest::run_source::readable_chain;
use crate::calendar::days::IndexDay;
use crate::results::daily::DayStatus;
use std::path::Path;
use time::Date;
use time::macros::date;

const UNTRUSTED: Date = date!(2026 - 08 - 27);
const GOOD: Date = date!(2026 - 09 - 01);
const REFUSED: Date = date!(2026 - 09 - 02);

fn archive(into: &Path) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let folder = into.join("INDICES/NIFTY");
    std::fs::create_dir_all(&folder).unwrap();
    for (root, date) in [
        ("archive", UNTRUSTED),
        ("archive", GOOD),
        ("broken/no_header", REFUSED),
    ] {
        let name = format!("{date}.bin.zst");
        let from = fixtures.join(root).join("INDICES/NIFTY").join(&name);
        std::fs::copy(from, folder.join(&name)).unwrap();
    }
}

#[test]
fn a_run_its_warm_up_and_an_optional_chain_agree_on_every_day() {
    let root = tempfile::tempdir().unwrap();
    archive(root.path());
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let listing = list_chain_days(root.path(), Some(nifty)).unwrap();
    for allowed in [false, true] {
        let warmed = chain_dates(root.path(), nifty, date!(2027 - 01 - 01), allowed).unwrap();
        let mut decided = Vec::new();
        for files in listing.days.clone() {
            let date = files.date;
            let left_out = IndexDay::read(files).left_out(allowed);
            let usable = left_out.is_none();
            assert_eq!(
                readable_chain(root.path(), nifty, date, allowed),
                usable,
                "{date}"
            );
            assert_eq!(warmed.contains(&date), usable, "{date}");
            decided.push((date, left_out.map(|(status, _)| status)));
        }
        let untrusted = (!allowed).then_some(DayStatus::AxisUntrusted);
        let expected = vec![
            (UNTRUSTED, untrusted),
            (GOOD, None),
            (REFUSED, Some(DayStatus::NoData)),
        ];
        assert_eq!(decided, expected, "untrusted allowed: {allowed}");
    }
}

fn warming() -> crate::spec::document::Document {
    crate::backtest::support::edited(|doc| {
        doc["timing"]["entry"] = serde_json::json!({ "between": ["09:15:00", "15:00:00"] });
        doc["entry"] = serde_json::json!({
            "type": "condition",
            "expr": "ema(bar(spot, \"5m\").close, 3) > 0",
            "max_entries": 1
        });
    })
}

#[test]
fn a_warming_sweep_reads_each_days_header_once() {
    use crate::archive::source::opens::take;
    use crate::backtest::input::Extras;
    use crate::backtest::support::{Bench, fields};
    use crate::backtest::trials::{Trial, run_trials, trial_document};
    use crate::candles::support::copied;
    use crate::results::fills::FILLS_FILE;
    use crate::spec::values::{ParamValue, ParamValues};
    use std::collections::BTreeMap;
    use std::sync::atomic::AtomicBool;
    let held = copied(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples"));
    let root = held.path().to_path_buf();
    let bench = Bench::written(held);
    let document = warming();
    let range = fields(date!(2026 - 10 - 20), date!(2026 - 10 - 28));
    let values: Vec<ParamValues> = ["15", "25", "40"]
        .map(|pct| BTreeMap::from([("sl_pct".to_string(), ParamValue::Number(pct.into()))]))
        .to_vec();
    let folders: Vec<tempfile::TempDir> = values
        .iter()
        .map(|_| tempfile::tempdir().unwrap())
        .collect();
    let trials: Vec<Trial<'_>> = values
        .iter()
        .zip(&folders)
        .map(|(values, folder)| Trial {
            values,
            folder: folder.path(),
        })
        .collect();
    let catalogue = bench.catalogue(&range);
    let scratch = tempfile::tempdir().unwrap();
    let input = bench.input(&document, range, &catalogue, scratch.path());
    take(&root);
    let stop = AtomicBool::new(false);
    let ran = run_trials(
        &input,
        &Extras::default(),
        &trials,
        1,
        &mut |_| {},
        &mut |_, _| {},
        &stop,
    );
    ran.unwrap();
    let headers: Vec<(String, u32)> = take(&root)
        .into_iter()
        .filter(|(_, count)| count.headers > 0)
        .map(|(path, count)| (path.display().to_string(), count.headers))
        .collect();
    let in_range = ["20", "21", "22", "23", "26", "28"]
        .map(|day| (format!("INDICES/NIFTY/2026-10-{day}.bin.zst"), 1));
    let mut wanted = vec![("INDICES/NIFTY/2026-10-19.bin.zst".to_string(), 1)];
    wanted.extend(in_range);
    assert_eq!(headers, wanted);
    for (values, folder) in values.iter().zip(&folders) {
        let alone = trial_document(&document, values).unwrap();
        let (own, summary) = bench.run(&alone, range);
        summary.unwrap();
        let read = |at: &Path| std::fs::read(at.join(FILLS_FILE)).unwrap();
        assert_eq!(read(own.path()), read(folder.path()), "{values:?}");
    }
}
