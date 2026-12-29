use crate::analyses::base_folder;
use crate::analysis_delete::{another, delete, done_base, names_in, rows};
use crate::commit_races::{AT_COMMIT, AT_THE_GATE, gate_on, refused_at_commit, until, watcher};
use crate::limits::support::{Ready, ready};
use crate::market_read::{claimed_elsewhere, run_files};
use crate::open::fifo_at;
use rustix::fs::OFlags;
use serde_json::json;
use sqlx::{Connection, PgConnection};
use ssp_app::clock::Clock;
use ssp_app::jobs::queue::CLAIM_LOCK;
use ssp_core::results::SSP_SCHEMA;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration as Wait, Instant};
use uuid::Uuid;

const PATIENCE: Wait = Wait::from_secs(20);
const VIEW: &str = "view";

struct Worker {
    url: String,
    folder: PathBuf,
    earlier: Uuid,
    newer: Uuid,
}

enum Claim {
    TooEarly,
    Held,
    Taken,
}

fn record(id: Uuid) -> String {
    json!({"analysis_id": id, "ssp_schema": SSP_SCHEMA}).to_string()
}

fn opened_by_a_reader(fifo: &Path) -> File {
    let deadline = Instant::now() + PATIENCE;
    let without_waiting = i32::try_from(OFlags::NONBLOCK.bits()).unwrap();
    let mut writing = OpenOptions::new();
    writing.write(true).custom_flags(without_waiting);
    loop {
        match writing.open(fifo) {
            Ok(file) => return file,
            Err(error) => assert!(Instant::now() < deadline, "{}: {error}", fifo.display()),
        }
        std::thread::sleep(Wait::from_millis(5));
    }
}

impl Worker {
    async fn claims(&self) -> Claim {
        let mut connection = PgConnection::connect(&self.url).await.unwrap();
        let mut claiming = connection.begin().await.unwrap();
        let stands = sqlx::query_scalar("select exists (select 1 from analyses where id = $1)");
        if stands
            .bind(self.earlier)
            .fetch_one(&mut *claiming)
            .await
            .unwrap()
        {
            return Claim::TooEarly;
        }
        let free: bool = sqlx::query_scalar("select pg_try_advisory_xact_lock($1)")
            .bind(CLAIM_LOCK)
            .fetch_one(&mut *claiming)
            .await
            .unwrap();
        if !free {
            return Claim::Held;
        }
        let claimed = sqlx::query(
            "update jobs set status = 'claimed', claimed_by = 'a worker', \
             lease_until = now() + interval '1 hour' \
             where status = 'queued' and target->>'analysis_id' = $1",
        )
        .bind(self.newer.to_string())
        .execute(&mut *claiming)
        .await
        .unwrap();
        assert_eq!(claimed.rows_affected(), 1);
        claiming.commit().await.unwrap();
        Claim::Taken
    }

    async fn claims_in_its_turn(&self) -> Claim {
        let deadline = Instant::now() + PATIENCE;
        loop {
            match self.claims().await {
                Claim::Held if Instant::now() < deadline => {
                    tokio::time::sleep(Wait::from_millis(5)).await;
                }
                claim => return claim,
            }
        }
    }

    fn starts(&self) {
        for name in names_in(&self.folder) {
            let path = self.folder.join(&name);
            match name.as_str() {
                VIEW => {}
                _ if path.is_dir() => fs::remove_dir_all(path).unwrap(),
                _ => fs::remove_file(path).unwrap(),
            }
        }
        fs::write(self.folder.join("job.json"), record(self.newer)).unwrap();
    }

    fn started_while_the_outputs_are_judged(&self) -> bool {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let manifest = self.folder.join("manifest.json");
        loop {
            let mut reading = opened_by_a_reader(&manifest);
            let claim = runtime.block_on(self.claims());
            match claim {
                Claim::TooEarly => {
                    fs::remove_file(&manifest).unwrap();
                    fifo_at(&manifest);
                }
                Claim::Held => {}
                Claim::Taken => self.starts(),
            }
            reading.write_all(record(self.earlier).as_bytes()).unwrap();
            drop(reading);
            match claim {
                Claim::TooEarly => {}
                Claim::Held => return false,
                Claim::Taken => return true,
            }
        }
    }
}

async fn emptied(folder: &Path) -> bool {
    tokio::time::timeout(Wait::from_secs(10), async {
        while names_in(folder) != [VIEW] {
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    })
    .await
    .is_ok()
}

fn set_aside(ready: &Ready) -> Vec<String> {
    let deleted = format!("users/{}/.deleted", ready.work.owner_id);
    names_in(&ready.work.app.data_path().join(deleted))
}

#[tokio::test]
async fn an_analysis_that_starts_as_an_earlier_one_s_files_move_keeps_its_own() {
    let ready = ready().await;
    let earlier = done_base(&ready).await;
    let (newer, _) = another(&ready).await;
    let folder = base_folder(&ready);
    fs::remove_file(folder.join("manifest.json")).unwrap();
    fifo_at(&folder.join("manifest.json"));
    let worker = Worker {
        url: ready.work.app.database_url().to_string(),
        folder: folder.clone(),
        earlier,
        newer,
    };
    let judging = std::thread::spawn(move || {
        let started = worker.started_while_the_outputs_are_judged();
        (worker, started)
    });
    let deleted = delete(&ready, earlier).await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    let (worker, started) = judging.join().unwrap();
    if !started {
        assert_eq!(names_in(&folder), [VIEW]);
        assert!(matches!(worker.claims_in_its_turn().await, Claim::Taken));
        worker.starts();
    }
    assert_eq!(names_in(&folder), ["job.json", VIEW]);
    let kept = fs::read_to_string(folder.join("job.json")).unwrap();
    assert_eq!(kept, record(newer));
    assert!(set_aside(&ready).is_empty());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn outputs_a_claimed_analysis_is_about_to_replace_are_left_to_it() {
    let ready = ready().await;
    let earlier = done_base(&ready).await;
    let (newer, job) = another(&ready).await;
    let now = ready.work.app.clock.now();
    claimed_elsewhere(&ready.work.app.pool, job, now).await;
    let before = run_files(&ready);
    let deleted = delete(&ready, earlier).await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert_eq!(rows(&ready, earlier).await, 0);
    assert_eq!(rows(&ready, newer).await, 1);
    assert_eq!(run_files(&ready), before);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_analysis_whose_client_leaves_during_its_commit_still_loses_its_outputs() {
    let ready = ready().await;
    let id = done_base(&ready).await;
    let pool = watcher(&ready.work.app).await;
    let gate = gate_on(&pool, "delete on analyses", AT_COMMIT).await;
    tokio::select! {
        reply = delete(&ready, id) => panic!("answered before its commit: {}", reply.text),
        () = until(&pool, AT_THE_GATE) => {}
    }
    tokio::time::sleep(Wait::from_millis(500)).await;
    gate.commit().await.unwrap();
    let emptied = emptied(&base_folder(&ready)).await;
    assert!(emptied, "{:?}", names_in(&base_folder(&ready)));
    assert_eq!(rows(&ready, id).await, 0);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_analysis_whose_delete_is_refused_at_its_commit_keeps_its_row_and_outputs() {
    let ready = ready().await;
    let id = done_base(&ready).await;
    let before = run_files(&ready);
    refused_at_commit(&ready.work.app.pool, "delete on analyses").await;
    let refused = delete(&ready, id).await;
    assert_eq!(refused.status, 500, "{}", refused.text);
    assert_eq!(rows(&ready, id).await, 1);
    assert_eq!(run_files(&ready), before);
    ready.work.app.stop().await;
}
