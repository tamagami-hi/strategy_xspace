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
