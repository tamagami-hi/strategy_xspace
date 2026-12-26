use crate::app::{Auth, Reply, TestApp};
use crate::replays::{REPLAYS, control, scans_seen};
use crate::whatif_files::{write_chain, write_index};
use crate::whatif_world::{DAY, EXPIRY, OPENS_AT, WHOLE, World, ends, holidays, levels};
use reqwest::Method;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

mod added;
mod kept;
mod offer;
mod reading;
mod spread;

const LATE: u64 = 345;
const LEFT: usize = 16;
const LONG: Duration = Duration::from_secs(180);
const LARGEST_ANSWER: usize = 1024 * 1024;
const ENTERS: &str = "01a18e00-0000-7000-8000-00000000000a";

fn entered_first() -> String {
    let mut sql = format!(
        "insert into users (id, username, role, password_hash, must_change_password, active)
         values ('{ENTERS}', 'enters', 'user', 'none', false, false);
         insert into risk_free_rates (effective_from, rate_ppb, entered_at, source)
         values ('2020-01-01', 60000000, now(), 'rbi_import');
         insert into market_events (date, kind, description, source, entered_by, entered_at)
         values ('{DAY}', 'budget', 'a made-up budget', 'a test', '{ENTERS}', now());"
    );
    for row in holidays() {
        sql.push_str(&format!(
            "insert into exchange_holidays
             (date, exchange, description, source, entered_by, entered_at)
             values ('{}', 'NSE', 'made up', 'a test', '{ENTERS}', now());",
            row.date
        ));
    }
    sql
}

struct Held {
    app: TestApp,
    ann: Auth,
    bob: Auth,
}

impl Held {
    async fn over(world: &World, whatif: Option<&Path>) -> Self {
        let (archive, candles) = (world.archive(), world.candles());
        let changes = [
            ("SSP_ARCHIVE_DIR", archive.to_str()),
            ("SSP_CANDLES_DIR", candles.to_str()),
            ("SSP_WHATIF_DIR", whatif.and_then(Path::to_str)),
        ];
        let app = TestApp::start_after(&entered_first(), &changes).await;
        scans_seen(&app).await;
        let admin = app.admin().await;
        let ann = app.user(&admin, "ann").await;
        let bob = app.user(&admin, "bob").await;
        Self { app, ann, bob }
    }

    async fn of(world: &World) -> Self {
        Self::over(world, Some(&world.folder())).await
    }

    async fn opened(&self, source: Option<&str>, minute: u64) -> String {
        let mut body = json!({"date": DAY.to_string(), "underlying": "NIFTY"});
        if let Some(source) = source {
            body["source"] = json!(source);
        }
        let opened = self.app.call(Method::POST, REPLAYS, &self.ann, Some(body));
        let opened = opened.await;
        assert_eq!(opened.status, 201, "{}", opened.text);
        let id = opened.body["replay_id"].as_str().unwrap().to_string();
        self.go_to(&id, ends(minute)).await;
        id
    }

    async fn go_to(&self, id: &str, second: u64) -> Value {
        let seek = json!({"action": "seek", "ts": second * 1_000});
        let moved = control(&self.app, &self.ann, id, seek).await;
        assert_eq!(moved.status, 200, "{}", moved.text);
        moved.body["state"]["what_if"].clone()
    }

    async fn put(&self, id: &str, body: Value) -> Reply {
        let path = format!("{REPLAYS}/{id}/what-if");
        let put = self.app.call(Method::PUT, &path, &self.ann, Some(body));
        put.await
    }

    async fn picture(&self, id: &str, of: &str) -> Reply {
        let path = format!("{REPLAYS}/{id}/what-if/picture?of={of}");
        self.app.call(Method::GET, &path, &self.ann, None).await
    }

    async fn drawn_at(&self, id: &str, minute: u64) -> Value {
        let (path, began) = (format!("{REPLAYS}/{id}"), Instant::now());
        loop {
            let read = self.app.call(Method::GET, &path, &self.ann, None).await;
            let state = read.body["what_if"].clone();
            if state["minute_ts"] == json!(ends(minute) * 1_000) {
                return state;
            }
            assert!(began.elapsed() < LONG, "{state}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

fn refused_for(reply: &Reply) -> (u16, String, String) {
    let error = &reply.body["error"];
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    (
        reply.status,
        text(&error["code"]),
        text(&error["details"][0]["code"]),
    )
}

fn unbuilt(answer: &Value, at: &str, found: &mut Vec<String>) {
    match answer {
        Value::String(text) if text == "not_built_yet" => found.push(at.to_string()),
        Value::Array(held) => held.iter().for_each(|value| unbuilt(value, at, found)),
        Value::Object(held) => held
            .iter()
            .for_each(|(name, value)| unbuilt(value, &format!("{at}/{name}"), found)),
        _ => {}
    }
}

fn holds_its_paths(chart: &Value) {
    let grid = &chart["grid"];
    let numbers = |row: &Value| -> u64 {
        let row = row.as_array().unwrap().iter();
        row.map(|count| count.as_u64().unwrap()).sum()
    };
    let rows = |name: &str| grid[name].as_array().unwrap().clone();
    let counted = rows("counts").iter().map(numbers).collect::<Vec<u64>>();
    let beyond = rows("beyond").iter().map(numbers).collect::<Vec<u64>>();
    assert_eq!(counted.len(), LEFT);
    let of = counted
        .iter()
        .zip(&beyond)
        .map(|(inside, out)| inside + out);
    assert!(of.clone().all(|paths| paths == 2_000), "{}", chart["of"]);
    for values in [
        &chart["edges"]["lower"],
        &chart["middle"],
        &chart["lines"][2]["values"],
    ] {
        assert_eq!(values.as_array().unwrap().len(), LEFT);
    }
    assert_eq!(chart["lines"][3], Value::Null);
}

#[tokio::test]
async fn a_start_answers_its_setting_and_the_charts_that_are_asked_for() {
    let world = World::new();
    let held = Held::of(&world).await;
    let id = held.opened(Some("candles"), LATE).await;
    let set = held.put(&id, json!({"seed": 417})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    let minute = json!(ends(LATE) * 1_000);
    let told = [
        ("version", json!(1)),
        ("seed", json!(417)),
        ("rule_version", json!(1)),
        ("line", Value::Null),
        ("start_ts", minute.clone()),
        ("minute_ts", minute.clone()),
        ("day", json!(DAY.to_string())),
        ("expiry", json!(EXPIRY.to_string())),
        ("days_left", json!(2)),
        ("closes_ts", json!(ends(360) * 1_000)),
        ("vix_x100", json!(1_400)),
        ("vix_group", Value::Null),
        (
            "events",
            json!([{"day": DAY.to_string(), "kind": "budget", "words": "a made-up budget"}]),
        ),
        ("warnings", json!(["not_judged_yet", "budget_day"])),
    ];
    for (name, wanted) in told {
        assert_eq!(set.body[name], wanted, "{name}");
    }
    assert_eq!(set.body["strikes"]["step_paise"], 5_000);
    assert!(set.body["past_days"]["alike"].as_u64().unwrap() >= 100);
    let numbers = json!([
        {"name": "follows_a_fall", "value": 0.6, "from": 0.5, "to": 0.7},
        {"name": "follows_a_rise", "value": 0.4, "from": 0.30000000000000004, "to": 0.5},
        {"name": "with_the_clock", "value": 0.3, "from": 0.2, "to": 0.4},
        {"name": "by_itself_an_hour", "value": 0.01, "from": 0.0, "to": 0.02},
    ]);
    assert_eq!(
        set.body["rests_on"],
        json!({"days": 700, "numbers": numbers})
    );
    let of = format!("spot,atm_straddle,atm_iv,futures_gap,pe:{OPENS_AT},straddle:{OPENS_AT}");
    let picture = held.picture(&id, &of).await;
    assert_eq!(picture.status, 200, "{}", picture.text);
    let body = &picture.body;
    assert_eq!(
        (&body["version"], &body["minutes"]),
        (&json!(1), &json!(LEFT))
    );
    let charts = body["charts"].as_array().unwrap();
    let names: Vec<&str> = charts
        .iter()
        .map(|chart| chart["of"].as_str().unwrap())
        .collect();
    assert_eq!(names.join(","), of);
    charts.iter().for_each(holds_its_paths);
    let spot = &charts[0];
    assert_eq!(
        spot["edges"]["lower"][0],
        json!((levels(DAY)[LATE as usize] + 2) / 5 * 5)
    );
    assert_eq!(spot["tables"].as_array().unwrap().len(), 3);
    assert_eq!(spot["pivots"]["session"], "2026-08-27");
    assert_eq!(spot["pivots"]["levels"].as_array().unwrap().len(), 12);
    let volatility = charts[2]["middle"][0].as_i64().unwrap();
    assert!((120_000..140_000).contains(&volatility), "{volatility}");
    assert_eq!(body["first"]["lower"], spot["edges"]["lower"]);
    assert_eq!(body["ago"]["from_ts"], Value::Null);
    assert_eq!(body["halted"], json!({"paths": 0, "from_ts": null}));
    let expected = &body["expected"];
    let percent = |name: &str| expected[name].as_f64().unwrap();
    assert!(percent("options_percent") > 0.0 && percent("half_of_the_paths_percent") > 0.0);
    assert!(
        expected["further_apart_than_95_of_100_days"].is_boolean(),
        "{expected}"
    );
    assert_eq!(body["turns"]["on_the_paths"]["down_and_up"]["of"], 2_000);
    let path = format!("{REPLAYS}/{id}/what-if");
    let dropped = held.app.call(Method::DELETE, &path, &held.ann, None).await;
    assert_eq!(dropped.status, 204);
    assert_eq!(held.picture(&id, "spot").await.status, 404);
}

#[tokio::test]
async fn the_whole_day_after_the_minute_altered_changes_no_answer() {
    let world = World::new();
    let held = Held::of(&world).await;
    let mut answers = Vec::new();
    let id = held.opened(Some("candles"), LATE).await;
    held.put(&id, json!({"seed": 417})).await;
    let of = format!("spot,atm_straddle,atm_iv,futures_gap,pe:{OPENS_AT}");
    answers.push(held.picture(&id, &of).await);
    drop(held);
    let mut other = levels(DAY);
    for level in &mut other[LATE as usize + 1..] {
        *level += 40_000;
    }
    write_chain(&world.candles(), &other);
    let nifty = ("NIFTY", "NSE:NIFTY50-INDEX");
    write_index(&world.candles(), nifty, DAY, &other[..=WHOLE]);
    let held = Held::of(&world).await;
    let id = held.opened(Some("candles"), LATE).await;
    held.put(&id, json!({"seed": 417})).await;
    answers.push(held.picture(&id, &of).await);
    assert_eq!(answers[0].status, 200, "{}", answers[0].text);
    assert!(
        answers[0].text == answers[1].text,
        "the minute's picture changed"
    );
    held.go_to(&id, ends(LATE + 1)).await;
    held.drawn_at(&id, LATE + 1).await;
    let later = held.picture(&id, &of).await;
    assert!(
        later.body["charts"][0]["edges"]["lower"][0]
            .as_i64()
            .unwrap()
            > 0
    );
    assert!(later.text != answers[0].text);
}

#[tokio::test]
async fn a_day_by_the_second_tells_where_the_real_price_stands_and_going_back_answers_the_same() {
    let world = World::new();
    let held = Held::of(&world).await;
    let id = held.opened(None, LATE).await;
    let set = held.put(&id, json!({"seed": 417})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    let first = held.picture(&id, "spot").await.body["charts"].clone();
    let state = held.go_to(&id, ends(LATE) + 30).await;
    assert_eq!(state["near"]["ts"], json!((ends(LATE) + 30) * 1_000));
    assert_eq!(state["version"], 1);
    held.go_to(&id, ends(LATE + 2)).await;
    held.drawn_at(&id, LATE + 2).await;
    assert_ne!(held.picture(&id, "spot").await.body["charts"], first);
    held.go_to(&id, ends(LATE)).await;
    let state = held.drawn_at(&id, LATE).await;
    assert_eq!(state["version"], 3);
    assert_eq!(held.picture(&id, "spot").await.body["charts"], first);
}

#[tokio::test]
async fn what_cannot_be_asked_is_refused_and_another_user_s_replay_is_not_found() {
    let world = World::new();
    let held = Held::of(&world).await;
    let id = held.opened(Some("candles"), LATE).await;
    let path = format!("{REPLAYS}/{id}/what-if");
    for (method, path, body) in [
        (Method::PUT, path.clone(), Some(json!({"seed": 1}))),
        (Method::DELETE, path.clone(), None),
        (Method::GET, format!("{path}/picture?of=spot"), None),
    ] {
        let other = held.app.call(method, &path, &held.bob, body).await;
        assert_eq!(other.status, 404, "{path}");
    }
    assert_eq!(held.picture(&id, "spot").await.status, 404, "none is set");
    for body in [
        json!({"seed": 4_294_967_296_u64}),
        json!({"seed": 1, "more": 2}),
        json!({"line": {"kind": "ordinary", "which": 2}}),
        json!({"line": {"kind": "target", "level_paise": 0, "at_ts": 1}}),
        json!({"line": {"kind": "day", "date": "soon", "sized": true, "gap": false}}),
    ] {
        assert_eq!(held.put(&id, body.clone()).await.status, 400, "{body}");
    }
    let drawn = held.put(&id, json!({})).await;
    assert_eq!(drawn.status, 200, "{}", drawn.text);
    assert!(drawn.body["seed"].as_u64().unwrap() <= u64::from(u32::MAX));
    let nine = (0..9).map(|at| format!("pe:{}", OPENS_AT + at * 5_000));
    let nine = nine.collect::<Vec<String>>().join(",");
    for of in [
        "",
        "gamma",
        "pe:0",
        "iv:pe:2500000",
        "pe:2500001",
        nine.as_str(),
    ] {
        assert_eq!(held.picture(&id, of).await.status, 400, "{of}");
    }
    let instrument = json!({"kind": "CE", "expiry": EXPIRY.to_string(), "strike_paise": OPENS_AT});
    let order = json!({"instrument": instrument, "side": "buy", "lots": 1});
    let orders = format!("{REPLAYS}/{id}/orders");
    let placed = held.app.call(Method::POST, &orders, &held.ann, Some(order));
    let placed = placed.await;
    assert_eq!(placed.status, 422, "{}", placed.text);
    assert_eq!(refused_for(&placed).2, "what_if_attached");
    held.go_to(&id, ends(360)).await;
    let late = refused_for(&held.put(&id, json!({"seed": 1})).await);
    let wanted = (422, "what_if_refused".to_string(), "too_late".to_string());
    assert_eq!(late, wanted);
}

#[tokio::test]
async fn without_an_installed_rule_no_what_if_starts() {
    let world = World::new();
    let held = Held::over(&world, None).await;
    let id = held.opened(Some("candles"), LATE).await;
    let refused = refused_for(&held.put(&id, json!({"seed": 1})).await);
    let wanted = (422, "what_if_refused".to_string(), "no_rule".to_string());
    assert_eq!(refused, wanted);
}

#[tokio::test]
async fn every_part_that_is_not_built_yet_is_named_here_before_a_release() {
    let world = World::new();
    let held = Held::of(&world).await;
    let id = held.opened(Some("candles"), LATE).await;
    let line = json!({"kind": "move", "percent": 1.5});
    let set = held.put(&id, json!({"seed": 417, "line": line})).await;
    assert_eq!((set.status, &set.body["line"]), (200, &line));
    let picture = held.picture(&id, "spot").await;
    let mut found = Vec::new();
    unbuilt(&picture.body, "picture", &mut found);
    assert_eq!(found, Vec::<String>::new());
}

#[tokio::test]
async fn a_picture_at_a_quarter_to_ten_is_small_enough_to_send_each_minute() {
    let world = World::new();
    let held = Held::of(&world).await;
    let id = held.opened(Some("candles"), 30).await;
    let set = held.put(&id, json!({"seed": 417})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    let path = format!("{REPLAYS}/{id}/what-if/picture?of=spot,atm_straddle");
    let (status, _, whole) = held.app.bytes(&path, &held.ann).await;
    let (_, headers, packed) = held.app.accepting(&path, &held.ann, "gzip").await;
    println!("whole {} bytes, packed {} bytes", whole.len(), packed.len());
    assert_eq!(
        (status, headers["content-encoding"].as_bytes()),
        (200, &b"gzip"[..])
    );
    assert!(whole.len() < LARGEST_ANSWER, "{}", whole.len());
}
