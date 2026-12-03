use super::*;

fn plan(stop: bool) -> Plan {
    Plan {
        stop: Arc::new(AtomicBool::new(stop)),
        carries_positions: false,
        objective: "net_pnl".to_string(),
        direction: Direction::Maximise,
        groups: PAPER_GROUPS,
        steps: Vec::new(),
        scopes: vec![Planned {
            window: None,
            trials: Vec::new(),
            others: Vec::new(),
            family_trials: 0,
        }],
    }
}

#[test]
fn a_job_stopped_while_its_figures_ran_writes_none_of_them() {
    let (data, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let found = written(data.path(), folder.path(), plan(true));
    assert_eq!(found, Err(STOPPED.to_string()));
    assert!(!folder.path().join(VALIDATION_FILE).exists());
    let view = folder.path().join(ANALYSIS_DIR).join(BASE_VIEW);
    assert!(!view.join(VIEW_DIR).join(VALIDATION_FILE).exists());
}

#[test]
fn a_job_still_running_writes_its_figures_in_the_sweep_and_its_view() {
    let (data, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    assert_eq!(written(data.path(), folder.path(), plan(false)), Ok(()));
    assert!(folder.path().join(VALIDATION_FILE).exists());
    let view = folder.path().join(ANALYSIS_DIR).join(BASE_VIEW);
    assert!(view.join(VIEW_DIR).join(VALIDATION_FILE).exists());
}

fn row_of(metrics: serde_json::Value) -> TrialRow {
    TrialRow {
        id: Uuid::nil(),
        trial_index: 0,
        parameters: None,
        metrics: Some(sqlx::types::Json(metrics)),
        is_oos: None,
        window_index: None,
        status: "done".to_string(),
    }
}

#[test]
fn a_never_traded_trial_enters_a_scope_at_a_sharpe_of_zero_and_unscored_otherwise() {
    let never = row_of(serde_json::json!({
        "sharpe": { "value": null }, "sharpe_lo": { "value": null },
        "sortino": { "value": null }, "days_traded": { "value": 0 },
        "net_pnl": { "value": 0 }, "trades_counted": "legs",
    }));
    assert_eq!(objective_of(&never, "sharpe", TradeUnit::Legs), Some(0.0));
    assert_eq!(
        objective_of(&never, "sharpe_lo", TradeUnit::Legs),
        Some(0.0)
    );
    assert_eq!(objective_of(&never, "sortino", TradeUnit::Legs), None);
    let unknown_day = row_of(serde_json::json!({
        "sharpe": { "value": null }, "days_traded": { "value": 0 },
        "net_pnl": { "value": null },
    }));
    assert_eq!(objective_of(&unknown_day, "sharpe", TradeUnit::Legs), None);
}
