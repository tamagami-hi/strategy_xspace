use super::*;
use std::time::Duration;
use tokio::sync::oneshot;

fn folder() -> (tempfile::TempDir, PathBuf) {
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("results");
    fs::create_dir(&folder).unwrap();
    (parent, folder)
}

#[test]
fn a_folder_whose_commit_was_never_asked_goes() {
    let (_parent, lost) = folder();
    drop(Uncommitted::new(lost.clone()));
    assert!(!lost.exists());
}

#[test]
fn a_folder_moved_before_its_commit_goes_from_where_it_is() {
    let (parent, finished) = folder();
    let mut moved = Uncommitted::new(parent.path().join("partial"));
    moved.moved_to(finished.clone());
    assert_eq!(moved.path(), finished);
    drop(moved);
    assert!(!finished.exists());
}

#[tokio::test]
async fn a_folder_stays_once_its_commit_is_answered() {
    let (_parent, kept) = folder();
    let committed = Uncommitted::new(kept.clone()).settled_by(async { Ok(()) });
    committed.await.unwrap();
    assert!(kept.exists());
}

#[tokio::test]
async fn a_folder_stays_when_its_commit_s_answer_is_lost() {
    let (_parent, kept) = folder();
    let lost = async { Err(sqlx::Error::Io(io::ErrorKind::ConnectionReset.into())) };
    let answer = Uncommitted::new(kept.clone()).settled_by(lost).await;
    assert!(answer.is_err());
    assert!(kept.exists());
}

#[tokio::test]
async fn a_folder_stays_when_the_one_who_asked_goes_before_the_answer() {
    let (_parent, kept) = folder();
    let (started, seen) = oneshot::channel();
    let (answer, answered) = oneshot::channel();
    let asked = Uncommitted::new(kept.clone()).settled_by(async move {
        started.send(()).unwrap();
        answered.await.unwrap()
    });
    let asking = tokio::spawn(asked);
    seen.await.unwrap();
    asking.abort();
    assert!(asking.await.unwrap_err().is_cancelled());
    answer.send(Ok(())).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(kept.exists());
}

#[test]
fn a_folder_stays_when_the_app_stops_before_the_answer() {
    let (_parent, kept) = folder();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (started, seen) = std::sync::mpsc::channel();
    runtime.spawn(Uncommitted::new(kept.clone()).settled_by(async move {
        started.send(()).unwrap();
        std::future::pending().await
    }));
    seen.recv_timeout(Duration::from_secs(10)).unwrap();
    drop(runtime);
    assert!(kept.exists());
}
