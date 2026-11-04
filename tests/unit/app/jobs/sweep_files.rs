use super::*;

#[test]
fn a_trial_whose_report_failed_stays_an_error_and_is_never_counted_done() {
    let failed = counted(Err("no metrics".to_string()), 7);
    assert_eq!(failed, Err("no metrics".to_string()));
}

#[test]
fn a_finished_trial_carries_what_its_folder_holds() {
    let report = counted(Ok(json!({"days_total": 2})), 7).unwrap();
    assert_eq!(report, json!({"days_total": 2, "results_bytes": 7}));
}

#[test]
fn a_trial_folder_goes_unless_its_row_was_recorded() {
    let parent = tempfile::tempdir().unwrap();
    let (lost, kept) = (parent.path().join("lost"), parent.path().join("kept"));
    fs::create_dir(&lost).unwrap();
    fs::create_dir(&kept).unwrap();
    drop(Unrecorded::new(lost.clone()));
    Unrecorded::new(kept.clone()).keep();
    assert!(!lost.exists());
    assert!(kept.exists());
}
