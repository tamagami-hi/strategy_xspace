use super::attached::{attached_on, post, seek};
use super::{Heard, control, listen, run_clock, scans_seen, until, until_at};
use crate::limits::support::{Work, archived};
use crate::strategy::{create, edited};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::Duration;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

const DAY: &str = "2026-10-26";

pub(super) fn ms(at: OffsetDateTime) -> u64 {
    (at.unix_timestamp() * 1_000) as u64
}

fn points(value: i64) -> Value {
    json!({ "type": "points", "value_paise": value })
}

const LADDER: &str = r#"straddle("atm") crosses_above 1.02 * first_known(ema(straddle("atm"), 5), ema(straddle("atm"), 3))"#;

async fn bare(work: &Work, name: &str, edit: impl FnOnce(&mut Value)) -> Uuid {
    let spec = edited(|spec| {
        for leg in 0..2 {
            spec["legs"][leg]["risk"]["stop_loss"] = Value::Null;
            spec["legs"][leg]["reentry"] = Value::Null;
        }
        spec["overall_risk"] = Value::Null;
        spec["parameters"] = json!({});
        edit(spec);
    });
    let made = create(&work.app, &work.owner, name, spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    made.body["id"].as_str().unwrap().parse().unwrap()
}

pub(super) async fn trailed(work: &Work) -> Uuid {
    bare(work, "trailed", |spec| {
        let risk = &mut spec["legs"][0]["risk"];
        risk["stop_loss"] = points(3_000);
        risk["target"] = points(2_000);
        risk["trailing"] = json!({ "x": points(900), "y": points(500) });
    })
    .await
}

pub(super) async fn opened(work: &Work, strategy: Uuid) -> (String, Value) {
    scans_seen(&work.app).await;
    let reply = post(&work.app, &work.owner, attached_on(strategy, DAY)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    (id, reply.body["grid"].clone())
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Merged {
    defs: Value,
    seconds: Vec<u64>,
    lines: BTreeMap<String, Vec<Value>>,
    steps: Vec<Value>,
    marks: Vec<Value>,
}

impl Merged {
    fn add(&mut self, event: &Value) {
        if event["from_start"] == true {
            *self = Self {
                defs: event["defs"].clone(),
                ..Self::default()
            };
        }
        let mut second = event["from_ts"].as_u64();
        if let Some(first) = second {
            self.seconds.push(first);
        }
        for after in event["after"].as_array().unwrap() {
            second = second.map(|at| at + after.as_u64().unwrap() * 1_000);
            self.seconds.extend(second);
        }
        for (key, values) in event["lines"].as_object().unwrap() {
            let held = self.lines.entry(key.clone()).or_default();
            held.extend(values.as_array().unwrap().iter().cloned());
        }
        self.steps
            .extend(event["steps"].as_array().unwrap().iter().cloned());
        self.marks
            .extend(event["marks"].as_array().unwrap().iter().cloned());
    }

    pub(super) fn of(events: &[Value]) -> Self {
        let mut merged = Self::default();
        events.iter().for_each(|event| merged.add(event));
        merged
    }

    pub(super) fn steps_of(&self, key: &str) -> Vec<(u64, Value)> {
        let found = self.steps.iter().filter(|step| step["key"] == key);
        let row = |step: &Value| (step["ts"].as_u64().unwrap(), step["value"].clone());
        found.map(row).collect()
    }
}

fn latest(event: &Value) -> u64 {
    let mut most = event["from_ts"].as_u64().unwrap_or(0);
    let mut at = most;
    for after in event["after"].as_array().unwrap() {
        at += after.as_u64().unwrap() * 1_000;
        most = most.max(at);
    }
    let stamped = ["steps", "marks"].into_iter().flat_map(|name| {
        let listed = event[name].as_array().unwrap().iter();
        listed.map(|row| row["ts"].as_u64().unwrap())
    });
    stamped.fold(most, u64::max)
}

#[tokio::test]
async fn a_trailed_leg_s_levels_are_its_one_day_run_s_figures() {
    let work = archived().await;
    let strategy = trailed(&work).await;
    let (id, grid) = opened(&work, strategy).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    until(&heard, "levels", 1).await;
    seek(&work, &id, grid["last_ts"].as_u64().unwrap()).await;
    until(&heard, "end", 1).await;
    let merged = Merged::of(&heard.named("levels"));
    assert_eq!(
        merged.steps_of("leg:0:stop"),
        [
            (ms(datetime!(2026-10-26 09:20:01 +05:30)), json!(13_140.0)),
            (ms(datetime!(2026-10-26 09:24:12 +05:30)), json!(12_640.0)),
            (ms(datetime!(2026-10-26 11:42:17 +05:30)), Value::Null),
        ]
    );
    assert_eq!(
        merged.steps_of("leg:0:target"),
        [
            (ms(datetime!(2026-10-26 09:20:01 +05:30)), json!(8_140.0)),
            (ms(datetime!(2026-10-26 11:42:17 +05:30)), Value::Null),
        ]
    );
    let keys: Vec<&str> = merged
        .defs
        .as_array()
        .unwrap()
        .iter()
        .map(|def| def["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys[..3], ["book:mtm", "leg:0:stop", "leg:0:target"]);
    heard.hang_up();
    work.app.stop().await;
}

#[tokio::test]
async fn the_trailing_line_s_rung_streams_as_its_index() {
    let work = archived().await;
    let strategy = bare(&work, "laddered", |spec| {
        spec["exit_conditions"] = json!([{ "expr": LADDER, "exit": "all" }]);
    })
    .await;
    let (id, grid) = opened(&work, strategy).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    until(&heard, "levels", 1).await;
    seek(&work, &id, grid["last_ts"].as_u64().unwrap()).await;
    until(&heard, "end", 1).await;
    let merged = Merged::of(&heard.named("levels"));
    assert_eq!(
        merged.steps_of("exit:0:0:right:chosen")[..2],
        [
            (ms(datetime!(2026-10-26 09:20:01 +05:30)), json!(1.0)),
            (ms(datetime!(2026-10-26 09:24:13 +05:30)), json!(0.0)),
        ]
    );
    heard.hang_up();
    work.app.stop().await;
}

fn checked(heard: &Heard) {
    let mut pending: Vec<u64> = Vec::new();
    for (name, data) in heard.all() {
        match name.as_str() {
            "levels" => pending.push(latest(&data)),
            "state" => {
                let shown = data["ts"].as_u64().unwrap();
                assert!(
                    pending.iter().all(|at| *at <= shown),
                    "{pending:?} past {shown}"
                );
                pending.clear();
            }
            _ => {}
        }
    }
}

#[tokio::test]
async fn nothing_sent_is_past_the_replay_s_second_in_play_step_or_seek() {
    let work = archived().await;
    let strategy = trailed(&work).await;
    let (id, _) = opened(&work, strategy).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    until(&heard, "levels", 1).await;
    seek(&work, &id, ms(datetime!(2026-10-26 09:20:00 +05:30))).await;
    control(
        &work.app,
        &work.owner,
        &id,
        json!({"action": "speed", "speed": 60}),
    )
    .await;
    control(&work.app, &work.owner, &id, json!({"action": "play"})).await;
    run_clock(&work.app, 40, Duration::milliseconds(50)).await;
    control(&work.app, &work.owner, &id, json!({"action": "pause"})).await;
    let step = json!({"action": "step", "seconds": 2});
    control(&work.app, &work.owner, &id, step).await;
    seek(&work, &id, ms(datetime!(2026-10-26 11:42:16 +05:30))).await;
    let back = ms(datetime!(2026-10-26 09:24:13 +05:30));
    seek(&work, &id, back).await;
    until_at(&heard, back).await;
    let rewound = heard.named("levels");
    let last = rewound.last().unwrap();
    assert_eq!(last["from_start"], true);
    assert_eq!(last["rewound_to_ts"], back);
    checked(&heard);
    heard.hang_up();
    work.app.stop().await;
}

#[tokio::test]
async fn after_a_seek_back_the_record_is_a_fresh_replay_s_at_that_second() {
    let work = archived().await;
    let strategy = trailed(&work).await;
    let target = ms(datetime!(2026-10-26 12:30:00 +05:30));
    let (id, grid) = opened(&work, strategy).await;
    seek(&work, &id, grid["last_ts"].as_u64().unwrap()).await;
    seek(&work, &id, target).await;
    let back = listen(&work.app, &work.owner, &id).await;
    until(&back, "levels", 1).await;
    let (fresh_id, _) = opened(&work, strategy).await;
    seek(&work, &fresh_id, target).await;
    let fresh = listen(&work.app, &work.owner, &fresh_id).await;
    until(&fresh, "levels", 1).await;
    let rewound = Merged::of(&back.named("levels"));
    let stepped = Merged::of(&fresh.named("levels"));
    assert_eq!(rewound, stepped);
    assert_eq!(*rewound.seconds.last().unwrap(), target);
    back.hang_up();
    fresh.hang_up();
    work.app.stop().await;
}

#[tokio::test]
async fn a_new_connection_s_first_levels_event_is_every_event_before_it_put_together() {
    let work = archived().await;
    let strategy = trailed(&work).await;
    let (id, _) = opened(&work, strategy).await;
    let first = listen(&work.app, &work.owner, &id).await;
    until(&first, "levels", 1).await;
    for clock in [
        datetime!(2026-10-26 09:20:01 +05:30),
        datetime!(2026-10-26 09:24:14 +05:30),
        datetime!(2026-10-26 12:30:00 +05:30),
    ] {
        seek(&work, &id, ms(clock)).await;
    }
    until(&first, "levels", 4).await;
    let second = listen(&work.app, &work.owner, &id).await;
    until(&second, "levels", 1).await;
    let opening = second.named("levels")[0].clone();
    assert_eq!(opening["from_start"], true);
    assert_eq!(Merged::of(&[opening]), Merged::of(&first.named("levels")));
    first.hang_up();
    second.hang_up();
    work.app.stop().await;
}
