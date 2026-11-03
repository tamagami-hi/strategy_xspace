use crate::backtest::input::RunError;
use crate::backtest::support::{Bench, fields, files_in};
use crate::spec::support::example_a;
use crate::spec::validate::validate;
use serde_json::{Value, json};
use time::macros::date;

#[test]
fn a_typed_future_cannot_run_as_options_before_matrix_execution_is_built() {
    let bench = Bench::archive();
    for slot in ["current", "mid", "far"] {
        let mut input = example_a();
        input["legs"].as_array_mut().unwrap().truncate(1);
        input["legs"][0]["instrument"] = json!({ "type": "future", "slot": slot });
        input["legs"][0]["strike"] = Value::Null;
        let validation = validate(&input.to_string());
        assert!(validation.valid(), "{:?}", validation.issues);
        let document = validation.document.unwrap();
        let (folder, result) = bench.run(
            &document,
            fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29)),
        );
        assert_eq!(files_in(folder.path()), Vec::<String>::new());
        assert!(
            matches!(result, Err(RunError::Unsupported(ref message)) if message.contains(slot) && message.contains("future")),
            "{result:?}"
        );
    }
}

#[test]
fn a_mixed_option_and_future_document_is_refused_before_any_result_is_written() {
    let bench = Bench::archive();
    let mut input = example_a();
    input["legs"][1]["instrument"] = json!({ "type": "future", "slot": "current" });
    input["legs"][1]["strike"] = Value::Null;
    let validation = validate(&input.to_string());
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let (folder, result) = bench.run(
        &document,
        fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29)),
    );
    assert_eq!(files_in(folder.path()), Vec::<String>::new());
    assert!(
        matches!(result, Err(RunError::Unsupported(_))),
        "{result:?}"
    );
}
