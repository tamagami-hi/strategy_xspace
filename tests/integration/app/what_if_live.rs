use crate::app::{Auth, Reply, TestApp};
use crate::live_file::record_until;
use crate::replays::REPLAYS;
use crate::whatif_world::{RUNNING as DAY, RUNNING_EXPIRY as EXPIRY, World, ends_on};
use reqwest::Method;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};
use tempfile::TempDir;
use time::{Date, OffsetDateTime};

mod no_weighting;
mod restart;
mod running_day;

const LATE: usize = 340;
const LONG: Duration = Duration::from_secs(180);
const BETWEEN_LOOKS: Duration = Duration::from_millis(100);
const STATUS: &str = "/api/v1/live/status";
const ENTERED: &str = "insert into users
     (id, username, role, password_hash, must_change_password, active)
     values ('01a18e00-0000-7000-8000-00000000000a', 'enters', 'user', 'none', false, false);
     insert into risk_free_rates (effective_from, rate_ppb, entered_at, source)
     values ('2020-01-01', 60000000, now(), 'rbi_import');
     insert into market_sessions (exchange, segment, open, close, effective_from, source, note)
     values ('NSE', 'cm', '09:15', '15:30', '2022-01-01', 'a test', 'a test'),
     ('NSE', 'fo', '09:15', '15:30', '2022-01-01', 'a test', 'a test');";
const HOLIDAY: &str = "insert into exchange_holidays
     (date, exchange, description, source, entered_by, entered_at)
     values ('2026-12-25', 'NSE', 'made up', 'a test',
     '01a18e00-0000-7000-8000-00000000000a', now());";

fn ends(minute: u64) -> u64 {
    ends_on(DAY, minute)
}

fn on(day: Date, minute: usize) -> OffsetDateTime {
    let second = ends_on(day, minute as u64) + 2;
    OffsetDateTime::from_unix_timestamp(second as i64).unwrap()
}

struct Disk {
    day: Date,
    world: Arc<World>,
    folders: TempDir,
}

impl Disk {
    fn new() -> Self {
        static HELD: Mutex<Weak<World>> = Mutex::new(Weak::new());
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        let world = held.upgrade();
        let world = world.unwrap_or_else(|| Arc::new(World::running(DAY, EXPIRY)));
        *held = Arc::downgrade(&world);
        Self::of(DAY, world)
    }

    fn running(day: Date, expiry: Date) -> Self {
        Self::of(day, Arc::new(World::running(day, expiry)))
    }

    fn of(day: Date, world: Arc<World>) -> Self {
        let folders = tempfile::tempdir().unwrap();
        for name in ["running", "archive/INDICES/NIFTY", "data"] {
            std::fs::create_dir_all(folders.path().join(name)).unwrap();
        }
        Self {
            day,
            world,
            folders,
        }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.folders.path().join(name)
    }

    fn record_until(&self, minute: usize) {
        let from = (self.world.archive(), self.day);
        record_until((&from.0, from.1), &self.at("running"), minute);
    }

    fn archive_the_day(&self) {
        let file = format!("INDICES/NIFTY/{}.bin.zst", self.day);
        let whole = self.world.archive().join(&file);
        std::fs::copy(whole, self.at("archive").join(file)).unwrap();
        std::fs::remove_dir_all(self.at("running/INDICES")).unwrap();
    }
}

struct Morning {
    disk: Disk,
    app: TestApp,
    ann: Auth,
    bob: Auth,
}

impl Morning {
    async fn at(minute: usize) -> Self {
        Self::with(minute, &format!("{ENTERED}{HOLIDAY}")).await
    }

    async fn with(minute: usize, sql: &str) -> Self {
        Self::over(Disk::new(), minute, sql).await
    }

    async fn over(disk: Disk, minute: usize, sql: &str) -> Self {
        disk.record_until(minute);
        Self::on_disk(disk, minute, sql).await
    }

    async fn restarted(self, minute: usize) -> Self {
        self.app.stop().await;
        Self::on_disk(self.disk, minute, &format!("{ENTERED}{HOLIDAY}")).await
    }

    async fn on_disk(disk: Disk, minute: usize, sql: &str) -> Self {
        let folders = [
            ("SSP_ARCHIVE_DIR", disk.at("archive")),
            ("SSP_APP_DATA_DIR", disk.at("data")),
            ("SSP_RUNNING_DIR", disk.at("running")),
            ("SSP_CANDLES_DIR", disk.world.candles()),
            ("SSP_WHATIF_DIR", disk.world.folder()),
        ];
        let changes = folders
            .each_ref()
            .map(|(name, folder)| (*name, folder.to_str()));
        let app = TestApp::start_after_at(on(disk.day, minute), sql, &changes).await;
        let admin = app.admin().await;
        let ann = app.user(&admin, "ann").await;
        let bob = app.user(&admin, "bob").await;
        Self {
            disk,
            app,
            ann,
            bob,
        }
    }

    async fn go_on(&self, from: usize, to: usize) {
        self.disk.record_until(to);
        let day = self.disk.day;
        self.app.clock.advance(on(day, to) - on(day, from));
    }

    async fn status(&self) -> Value {
        self.app
            .call(Method::GET, STATUS, &self.ann, None)
            .await
            .body
    }

    async fn once_held(&self, minutes: usize) -> Value {
        let began = Instant::now();
        loop {
            let day = self.status().await["underlyings"][0].clone();
            if day["minutes"] == json!(minutes) {
                return day;
            }
            assert!(began.elapsed() < LONG, "{day}");
            tokio::time::sleep(BETWEEN_LOOKS).await;
        }
    }

    async fn post(&self, who: &Auth, body: Value) -> Reply {
        self.app.call(Method::POST, REPLAYS, who, Some(body)).await
    }

    async fn open(&self, who: &Auth) -> Value {
        let opened = self.post(who, live_on(self.disk.day)).await;
        assert_eq!(opened.status, 201, "{}", opened.text);
        opened.body
    }

    async fn on(&self, method: Method, (who, id): (&Auth, &str), path: &str, body: Value) -> Reply {
        let path = format!("{REPLAYS}/{id}{path}");
        let body = Some(body).filter(|body| !body.is_null());
        self.app.call(method, &path, who, body).await
    }

    async fn drawn_at(&self, on: (&Auth, &str), minute: usize) -> Value {
        let began = Instant::now();
        loop {
            let read = self.on(Method::GET, on, "", Value::Null).await;
            let wanted = json!(ends(minute as u64) * 1_000);
            if read.body["what_if"]["minute_ts"] == wanted {
                return read.body;
            }
            assert!(began.elapsed() < LONG, "{} {}", read.status, read.text);
            tokio::time::sleep(BETWEEN_LOOKS).await;
        }
    }
}

fn live_on(day: Date) -> Value {
    json!({"date": day.to_string(), "underlying": "NIFTY", "source": "live"})
}

fn today() -> Value {
    live_on(DAY)
}

fn refused(reply: &Reply) -> (u16, String, String) {
    let error = &reply.body["error"];
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let [code, reason] = [&error["code"], &error["details"][0]["code"]].map(text);
    (reply.status, code, reason)
}

fn is(status: u16, code: &str, reason: &str) -> (u16, String, String) {
    (status, code.to_string(), reason.to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_running_day_is_followed_minute_by_minute_under_one_id() {
    let morning = Morning::at(LATE).await;
    let (ann, bob) = (&morning.ann, &morning.bob);
    let day = morning.once_held(LATE).await;
    assert_eq!(
        (&day["underlying"], &day["refused"]),
        (&json!("NIFTY"), &Value::Null)
    );
    assert_eq!(day["expiry"], json!(EXPIRY.to_string()));
    let opened = morning.open(ann).await;
    let id = opened["replay_id"].as_str().unwrap().to_string();
    let on = (ann, id.as_str());
    let grid = &opened["grid"];
    assert_eq!(grid["first_ts"], json!(ends(0) * 1_000));
    assert_eq!(
        (&grid["step_seconds"], &grid["gaps"]),
        (&json!(60), &json!([]))
    );
    let seconds = grid["last_ts"].as_u64().unwrap() - grid["first_ts"].as_u64().unwrap();
    assert_eq!(grid["seconds"], json!(seconds / 1_000));
    assert_eq!(opened["chain"]["expiry"], json!(EXPIRY.to_string()));
    assert!(opened["chain"]["strikes"].as_array().unwrap().len() > 10);
    assert_eq!(opened["source"], "live");
    assert_eq!(opened["live"], json!({"snapshot": false, "what_if": null}));
    let set = morning.on(Method::PUT, on, "/what-if", json!({})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    let first = json!(ends(LATE as u64) * 1_000);
    assert_eq!(
        (&set.body["start_ts"], &set.body["version"]),
        (&first, &json!(1))
    );
    morning.go_on(LATE, LATE + 1).await;
    let state = morning.drawn_at(on, LATE + 1).await;
    assert_eq!(
        (&state["what_if"]["version"], &state["playing"]),
        (&json!(2), &json!(true))
    );
    let again = morning.post(ann, today()).await;
    assert_eq!((again.status, &again.body["replay_id"]), (200, &json!(id)));
    let stands = &again.body["live"]["what_if"];
    assert_eq!(
        (&stands["start_ts"], &stands["version"]),
        (&first, &json!(2))
    );
    let other = morning.open(bob).await["replay_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(other, id);
    let theirs = morning
        .on(Method::PUT, (bob, &other), "/what-if", json!({}))
        .await;
    assert_eq!(theirs.body["seed"], set.body["seed"]);
    for path in ["/what-if/picture?of=spot,atm_straddle", "/series?of=spot"] {
        let read = morning.on(Method::GET, on, path, Value::Null).await;
        assert_eq!(read.status, 200, "{path}: {}", read.text);
    }
    let series = morning
        .on(Method::GET, on, "/series?of=spot", Value::Null)
        .await
        .body;
    assert_eq!(series["value"].as_array().unwrap().len(), LATE + 1);
    let ts = ends(LATE as u64 + 1) * 1_000;
    let chain = morning
        .on(Method::GET, on, &format!("/chain?ts={ts}"), Value::Null)
        .await;
    assert_eq!((chain.status, &chain.body["ts"]), (200, &json!(ts)));
    for path in ["/what-if/chain", "/what-if/reading"] {
        let path = format!(
            "{path}?line=normal&ts={}&contract=atm_straddle",
            ts + 300_000
        );
        let read = morning.on(Method::GET, on, &path, Value::Null).await;
        assert_eq!(read.status, 200, "{path}: {}", read.text);
    }
    morning.app.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn it_takes_a_line_and_refuses_a_clock_a_seed_an_order_and_an_alert() {
    let morning = Morning::at(LATE).await;
    let ann = &morning.ann;
    morning.once_held(LATE).await;
    let id = morning.open(ann).await["replay_id"]
        .as_str()
        .unwrap()
        .to_string();
    let on = (ann, id.as_str());
    let set = morning
        .on(Method::PUT, on, "/what-if", json!({}))
        .await
        .body;
    let line = json!({"line": {"kind": "move", "percent": 0.4}});
    let with = morning.on(Method::PUT, on, "/what-if", line.clone()).await;
    assert_eq!(with.status, 200, "{}", with.text);
    assert_eq!(
        (&with.body["version"], &with.body["line"]),
        (&json!(2), &line["line"])
    );
    assert_eq!(with.body["start_ts"], set["start_ts"]);
    let seeded = json!({"seed": set["seed"], "line": null});
    let seeded = morning.on(Method::PUT, on, "/what-if", seeded).await;
    assert_eq!((seeded.status, &seeded.body["version"]), (200, &json!(3)));
    let clock = is(409, "live_has_no_clock", "");
    let other = json!({"seed": 5});
    let anew = morning.on(Method::PUT, on, "/what-if", other).await;
    assert_eq!(refused(&anew), clock);
    let paused = morning
        .on(Method::POST, on, "/control", json!({"action": "pause"}))
        .await;
    assert_eq!(refused(&paused), clock);
    let alert = json!({"kind": "underlying", "level_paise": 2_600_000, "crosses": "above"});
    let alert = morning.on(Method::POST, on, "/alerts", alert).await;
    assert!(alert.status >= 400, "{}", alert.text);
    let order = json!({"expiry": EXPIRY.to_string(), "contract": "ce", "strike_paise": 2_500_000,
        "side": "buy", "lots": 1});
    let order = morning.on(Method::POST, on, "/orders", order).await;
    assert!(order.status >= 400, "{}", order.text);
    morning.app.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cannot_be_opened_says_its_state_and_after_the_close_the_last_picture_is_read_on() {
    let morning = Morning::at(LATE).await;
    let ann = &morning.ann;
    morning.once_held(LATE).await;
    let with = |name: &str, value: Value| {
        let mut body = today();
        body[name] = value;
        body
    };
    let another_day = morning.post(ann, with("date", json!("2026-12-24"))).await;
    assert_eq!(refused(&another_day), is(409, "live_not_open", "closed"));
    let no_index = morning
        .post(ann, with("underlying", json!("RELIANCE")))
        .await;
    assert_eq!(no_index.status, 400);
    let run = with("run_id", json!("01a18e00-0000-7000-8000-00000000000b"));
    assert_eq!(morning.post(ann, run).await.status, 400);
    let id = morning.open(ann).await;
    let close = id["grid"]["last_ts"].as_u64().unwrap() / 1_000;
    let id = id["replay_id"].as_str().unwrap().to_string();
    let on = (ann, id.as_str());
    let set = morning
        .on(Method::PUT, on, "/what-if", json!({}))
        .await
        .body;
    let last = ((close - ends(0)) / 60) as usize;
    morning.go_on(LATE, last).await;
    let began = Instant::now();
    while morning.on(Method::GET, on, "", Value::Null).await.body["playing"] == json!(true) {
        assert!(began.elapsed() < LONG);
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
    let closed = is(409, "live_not_open", "closed");
    let anew = morning.on(Method::PUT, on, "/what-if", json!({})).await;
    assert_eq!(refused(&anew), closed);
    let version = json!({"version": set["version"]});
    let kept = morning.on(Method::PUT, on, "/what-if/kept", version).await;
    assert_eq!(refused(&kept), closed);
    let read = morning
        .on(Method::GET, on, "/what-if/picture?of=spot", Value::Null)
        .await;
    assert_eq!((read.status, &read.body["version"]), (200, &set["version"]));
    let again = morning.post(ann, today()).await;
    assert_eq!((again.status, &again.body["replay_id"]), (200, &json!(id)));
    assert_eq!(again.body["live"]["snapshot"], true);
    assert_eq!(again.body["live"]["what_if"]["minute_ts"], set["minute_ts"]);
    let theirs = morning.open(&morning.bob).await["live"].clone();
    assert_eq!(theirs["snapshot"], true);
    assert_eq!(theirs["what_if"]["minute_ts"], set["minute_ts"]);
    morning.app.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_that_cannot_be_made_is_named_in_the_status_and_in_the_refusal() {
    let morning = Morning::with(LATE, ENTERED).await;
    let ann = &morning.ann;
    let began = Instant::now();
    while morning.once_held(LATE).await["refused"] != json!("unread") {
        assert!(began.elapsed() < LONG, "the status never named it");
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
    let id = morning.open(ann).await["replay_id"]
        .as_str()
        .unwrap()
        .to_string();
    let set = morning
        .on(Method::PUT, (ann, &id), "/what-if", json!({}))
        .await;
    assert_eq!(refused(&set), is(422, "what_if_refused", "unread"));
    morning.app.stop().await;
}
