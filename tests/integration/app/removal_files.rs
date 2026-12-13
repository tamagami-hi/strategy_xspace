use crate::analyses::base_folder;
use crate::analysis_delete::{self, done_base, names_in};
use crate::app::{Auth, Reply};
use crate::commit_races::{AT_COMMIT, AT_THE_GATE, gate_on, until, watcher};
use crate::limits::support::Work;
use crate::open::fifo_at;
use crate::runs::RUNS;
use crate::sweep_job::swept;
use crate::sweeps::SWEEPS;
use reqwest::Method;
use rustix::fs::OFlags;
use ssp_app::jobs::builder::run_folder;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration as Wait, Instant};
use tokio::sync::oneshot;
use uuid::Uuid;

const PATIENCE: Wait = Wait::from_secs(20);
const SERIES_BYTES: usize = 1 << 20;

struct Reader {
    fifo: File,
    read: Vec<u8>,
}

impl Reader {
    fn open(fifo: &Path) -> Self {
        let without_waiting = i32::try_from(OFlags::NONBLOCK.bits()).unwrap();
        let fifo = OpenOptions::new()
            .read(true)
            .custom_flags(without_waiting)
            .open(fifo)
            .unwrap();
        Self {
            fifo,
            read: Vec::new(),
        }
    }

    fn more(&mut self) -> Option<usize> {
        let mut chunk = [0; 1 << 12];
        match self.fifo.read(&mut chunk) {
            Ok(found) => {
                self.read.extend_from_slice(&chunk[..found]);
                Some(found)
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => None,
            Err(error) => panic!("{error}"),
        }
    }

    fn first(&mut self) {
        let deadline = Instant::now() + PATIENCE;
        while self.more().unwrap_or(0) == 0 {
            assert!(Instant::now() < deadline, "nothing copied into the series");
            std::thread::sleep(Wait::from_millis(5));
        }
    }

    fn rest(&mut self) {
        let deadline = Instant::now() + PATIENCE;
        while self.more() != Some(0) {
            assert!(Instant::now() < deadline, "the copy never ended");
        }
    }
}

fn copied_once_answered(
    fifo: &Path,
    begun: oneshot::Sender<()>,
    answered: &mpsc::Receiver<()>,
) -> (bool, Vec<u8>) {
    let mut reader = Reader::open(fifo);
    reader.first();
    begun.send(()).unwrap();
    let in_time = answered.recv_timeout(PATIENCE).is_ok();
    reader.rest();
    (in_time, reader.read)
}

async fn called(work: &Work, method: Method, path: &str) -> Reply {
    work.app.call(method, path, &work.owner, None).await
}

fn user_folder(work: &Work, name: &str) -> PathBuf {
    let folder = format!("users/{}/{name}", work.owner_id);
    work.app.data_path().join(folder)
}

#[tokio::test]
async fn the_server_answers_while_a_sweep_s_series_is_still_being_copied() {
    let ready = crate::attribution_follow::settled_ready().await;
    let work = &ready.work;
    let sweep = swept(&ready).await;
    let (trial, daily): (Uuid, String) = sqlx::query_as(
        "select id, daily_path from trial_ledger where sweep_id = $1 order by id limit 1",
    )
    .bind(sweep)
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    let series: Vec<u8> = (0..SERIES_BYTES).map(|at| (at % 251) as u8).collect();
    fs::write(work.app.data_path().join(daily), &series).unwrap();
    let trials = user_folder(work, "trials");
    fs::create_dir_all(&trials).unwrap();
    let fifo = trials.join(format!("{trial}.parquet"));
    fifo_at(&fifo);
    let (begin, begun) = oneshot::channel();
    let (answer, answered) = mpsc::channel();
    let copying = std::thread::spawn(move || copied_once_answered(&fifo, begin, &answered));
    let path = format!("{SWEEPS}/{sweep}");
    let (removed, health) = tokio::join!(called(work, Method::DELETE, &path), async {
        begun.await.unwrap();
        let nobody = Auth::default();
        let health = work.app.call(Method::GET, "/health", &nobody, None).await;
        answer.send(()).ok();
        health
    });
    let (in_time, copied) = copying.join().unwrap();
    assert!(in_time, "nothing was answered while a series was copied");
    assert_eq!(health.status, 200, "{}", health.text);
    assert_eq!(removed.status, 204, "{}", removed.text);
    assert!(copied == series, "{} bytes copied", copied.len());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn what_a_failed_removal_left_behind_does_not_stop_a_later_one() {
    let ready = crate::attribution_follow::settled_ready().await;
    let work = &ready.work;
    let analysis = done_base(&ready).await;
    let deleted = user_folder(work, ".deleted");
    let left = [analysis, ready.run].map(|id| deleted.join(id.to_string()).join("tables"));
    for folder in &left {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("left"), "by a removal that failed").unwrap();
    }
    let reply = analysis_delete::delete(&ready, analysis).await;
    assert_eq!(reply.status, 204, "{}", reply.text);
    assert_eq!(names_in(&base_folder(&ready)), ["view"]);
    let run = called(work, Method::DELETE, &format!("{RUNS}/{}", ready.run)).await;
    assert_eq!(run.status, 204, "{}", run.text);
    assert!(!run_folder(work.app.data_path(), work.owner_id, ready.run).exists());
    assert!(left.iter().all(|folder| folder.join("left").exists()));
    assert_eq!(names_in(&deleted).len(), left.len());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_run_whose_client_leaves_during_its_commit_still_loses_its_folder() {
    let ready = crate::attribution_follow::settled_ready().await;
    let work = &ready.work;
    let folder = run_folder(work.app.data_path(), work.owner_id, ready.run);
    let pool = watcher(&work.app).await;
    let gate = gate_on(&pool, "delete on runs", AT_COMMIT).await;
    let path = format!("{RUNS}/{}", ready.run);
    tokio::select! {
        reply = called(work, Method::DELETE, &path) => {
            panic!("answered before its commit: {}", reply.text)
        }
        () = until(&pool, AT_THE_GATE) => {}
    }
    tokio::time::sleep(Wait::from_millis(500)).await;
    gate.commit().await.unwrap();
    let gone = tokio::time::timeout(Wait::from_secs(10), async {
        while folder.exists() {
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    });
    assert!(gone.await.is_ok(), "{} stayed", folder.display());
    ready.work.app.stop().await;
}
