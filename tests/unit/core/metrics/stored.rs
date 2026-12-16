use super::*;
use crate::backtest::support::{Bench, example, fields};
use crate::results::positions::{POSITIONS_FILE, Position};
use serde_json::Value;
use time::macros::date;

fn example_run() -> tempfile::TempDir {
    let bench = Bench::examples();
    let range = fields(date!(2026 - 10 - 26), date!(2026 - 10 - 28));
    let (folder, summary) = bench.run(&example(), range);
    summary.unwrap();
    folder
}

fn view_of(run: &Path) -> std::path::PathBuf {
    run.join("analysis/base/view")
}

#[test]
fn a_stored_view_reads_back_the_positions_its_run_wrote() {
    let folder = example_run();
    let run = folder.path();
    let found = stored_view(run, &view_of(run)).unwrap();
    let written: Vec<Position> = read_table(&view_of(run).join(POSITIONS_FILE)).unwrap();
    assert_eq!(found.positions.rows, written);
    assert_eq!(found.positions.legs, 5);
    assert_eq!(found.days.len(), 2);
}

fn with_document(run: &Path, edit: impl FnOnce(&mut Value)) {
    let path = run.join(RUN_FILE);
    let mut record: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    edit(&mut record["document"]);
    std::fs::write(&path, record.to_string()).unwrap();
}

#[test]
fn a_run_whose_document_a_later_rule_refuses_still_reads_its_positions() {
    let folder = example_run();
    let run = folder.path();
    let written = stored_view(run, &view_of(run)).unwrap();
    with_document(run, |document| {
        document["overall_risk"]["stop_loss"]["value_paise"] = Value::from(600_000);
    });
    let refused = std::fs::read_to_string(run.join(RUN_FILE)).unwrap();
    let refused: Value = serde_json::from_str(&refused).unwrap();
    let text = refused["document"].to_string();
    assert!(crate::spec::validate::validate(&text).document.is_none());
    assert_eq!(stored_view(run, &view_of(run)).unwrap(), written);
    assert_eq!(stored_books(run).unwrap(), Books::of(&example()));
}

#[test]
fn a_run_whose_document_cannot_be_read_says_so() {
    let folder = example_run();
    let run = folder.path();
    with_document(run, |document| document["legs"] = Value::from("none"));
    assert!(matches!(stored_books(run), Err(StoredError::Document)));
    assert!(matches!(
        stored_view(run, &view_of(run)),
        Err(StoredError::Document)
    ));
}
