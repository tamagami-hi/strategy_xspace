use super::*;

#[test]
fn a_run_is_written_under_its_partial_name_and_renamed_when_complete() {
    let root = tempfile::tempdir().unwrap();
    let runs = root.path().join("users/u1/runs");
    let folder = PartialFolder::create(&runs, "r1").unwrap();
    assert_eq!(folder.path(), runs.join(".r1.partial"));
    assert!(folder.path().is_dir());
    assert!(!runs.join("r1").exists());
    fs::write(folder.path().join("fills.parquet"), b"x").unwrap();
    let done = folder.finish().unwrap();
    assert_eq!(done, runs.join("r1"));
    assert!(done.join("fills.parquet").is_file());
    assert!(!runs.join(".r1.partial").exists());
}

#[test]
fn a_finished_folder_is_never_written_over() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("r1")).unwrap();
    let refused = PartialFolder::create(root.path(), "r1").unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
    assert!(!root.path().join(".r1.partial").exists());
    let folder = PartialFolder::create(root.path(), "r2").unwrap();
    fs::create_dir_all(root.path().join("r2")).unwrap();
    fs::write(root.path().join("r2/kept"), b"finished").unwrap();
    let refused = folder.finish().unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(root.path().join("r2/kept")).unwrap(), b"finished");
    assert!(!root.path().join(".r2.partial").exists());
}

#[test]
fn a_leftover_partial_folder_is_not_reused() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join(".r1.partial")).unwrap();
    let refused = PartialFolder::create(root.path(), "r1").unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
    let (said, partial) = (refused.to_string(), root.path().join(".r1.partial"));
    assert!(said.contains(&partial.display().to_string()), "{said}");
    assert!(said.contains("remove it once no run is writing"), "{said}");
}

#[test]
fn a_retried_job_replaces_what_a_crash_left_finished_or_partial() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("r1")).unwrap();
    fs::write(
        root.path().join("r1/fills.parquet"),
        b"renamed before the crash",
    )
    .unwrap();
    fs::create_dir_all(root.path().join(".r1.partial")).unwrap();
    fs::write(
        root.path().join(".r1.partial/fills.parquet"),
        b"half written",
    )
    .unwrap();
    let folder = PartialFolder::replace(root.path(), "r1").unwrap();
    assert!(!root.path().join("r1").exists());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    fs::create_dir_all(folder.path().join("analysis")).unwrap();
    fs::write(folder.path().join("analysis/view.json"), b"{}").unwrap();
    let done = folder.finish().unwrap();
    assert_eq!(fs::read(done.join("analysis/view.json")).unwrap(), b"{}");
    assert!(!root.path().join(".r1.partial").exists());
}

#[test]
fn a_partial_folder_is_removed_when_its_run_panics() {
    let root = tempfile::tempdir().unwrap();
    let folder = PartialFolder::create(root.path(), "r1").unwrap();
    fs::write(folder.path().join("fills.parquet"), b"half written").unwrap();
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _held = folder;
        panic!("an engine bug");
    }));
    assert!(unwound.is_err());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn a_partial_folder_dropped_unfinished_is_removed_and_a_finished_one_stays() {
    let root = tempfile::tempdir().unwrap();
    drop(PartialFolder::create(root.path(), "r1").unwrap());
    assert!(!root.path().join(".r1.partial").exists());
    let done = PartialFolder::create(root.path(), "r2")
        .unwrap()
        .finish()
        .unwrap();
    assert!(done.is_dir());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}
