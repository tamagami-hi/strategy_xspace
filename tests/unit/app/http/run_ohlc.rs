use super::*;
use crate::run_candles::RunCandles;
use ssp_core::candles::delta::DeltaForm;

#[test]
fn a_run_on_candles_without_them_is_told_every_member_delta_included() {
    for mode in [DataMode::Ohlc, DataMode::Hybrid] {
        let mut problems = Vec::new();
        assert_eq!(candles_asked(None, Some(mode), &mut problems), None);
        let named: Vec<(&str, &str)> = problems
            .iter()
            .map(|problem| (problem.path.as_str(), problem.problem.as_str()))
            .collect();
        assert_eq!(named.len(), 1, "{named:?}");
        assert_eq!(named[0].0, CANDLES);
        assert!(
            named[0].1.ends_with("path, slippage_paise, iv and delta"),
            "{}",
            named[0].1
        );
    }
}

#[test]
fn candles_that_name_no_delta_are_asked_on_black76() {
    let given = json!({ "path": "adverse", "slippage_paise": 50 });
    let mut problems = Vec::new();
    let asked = candles_asked(Some(&given), Some(DataMode::Ohlc), &mut problems);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        asked.map(|candles: RunCandles| candles.delta),
        Some(DeltaForm::Black76)
    );
}
