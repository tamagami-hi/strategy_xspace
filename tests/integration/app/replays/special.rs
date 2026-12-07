use super::attached::{attached_on, post, seek, wait_for};
use super::listen;
use crate::limits::support::{Work, archived};
use crate::runs::{post_run, run_body};
use crate::special_sessions::{entered, muhurat};
use crate::strategy::{create, edited};
use crate::walk_forward_held::finished_run;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::json::read_json;
use uuid::Uuid;

const DAY: &str = "2026-10-26";

struct Compared {
    end: Value,
    metrics: Value,
    replayed: Vec<Value>,
    ran: Vec<Value>,
}

fn timed(fill: &Value) -> Value {
    json!([fill["ts"], fill["leg"], fill["reason"]])
}

async fn compared(work: &Work, strategy: Uuid, choice: &str) -> Compared {
    let mut body = run_body(strategy, DAY, DAY);
    body["special_sessions"] = json!(choice);
    let posted = post_run(&work.app, &work.owner, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    finished_run(work, run).await;
    let folder = run_folder(work.app.data_path(), work.owner_id, run);
    let metrics: Value = read_json(&folder.join("metrics.json")).unwrap();
    let path = format!("/api/v1/runs/{run}/fills?limit=500");
    let listed = work.app.call(Method::GET, &path, &work.owner, None).await;
    let ran = listed.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(timed)
        .collect();
    let mut asked = attached_on(strategy, DAY);
    asked["strategy"]["special_sessions"] = json!(choice);
    let reply = post(&work.app, &work.owner, asked).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap();
    let last = reply.body["grid"]["last_ts"].as_u64().unwrap();
    let heard = listen(&work.app, &work.owner, id).await;
    seek(work, id, last).await;
    let end = wait_for(&heard, "end").await;
    let replayed = heard.rows("fill", "fills").iter().map(timed).collect();
    heard.hang_up();
    Compared {
        end,
        metrics,
        replayed,
        ran,
    }
}

#[tokio::test]
async fn a_replay_of_a_special_session_trades_its_hours_and_leaves_it_out_as_its_run_does() {
    let work = archived().await;
    let special = entered(&work.app, &work.admin, muhurat(DAY)).await;
    assert_eq!(special.status, 201, "{}", special.text);
    let spec = edited(|spec| spec["timing"]["entry"]["at"] = json!("11:42:00"));
    let made = create(&work.app, &work.owner, "late straddle", spec).await;
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let included = compared(&work, strategy, "include").await;
    assert!(!included.ran.is_empty());
    assert_eq!(included.replayed, included.ran);
    assert_eq!(included.end["summary"], included.metrics);
    assert_eq!(included.end["left_out_by"], json!([]));
    let left_out = compared(&work, strategy, "leave_out").await;
    assert_eq!(left_out.replayed, left_out.ran);
    assert_eq!(left_out.end["summary"], left_out.metrics);
    let named = json!([{"filter": "special_sessions", "day": "special", "setting": "leave_out"}]);
    assert_eq!(left_out.end["left_out_by"], named);
    work.app.stop().await;
}
