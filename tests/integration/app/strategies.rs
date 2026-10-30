use crate::app::{Auth, Reply, TestApp};
use crate::isolation::{caller_of, insert_run};
use reqwest::Method;
use serde_json::{Value, json};

const EXAMPLE_A: &str = r#"{
  "schema_version": 1,
  "name": "NIFTY 09:20 short straddle, SL 25%, re-entry at cost once",
  "description": "Sell the ATM call and put at 09:20; each leg stops at +25%; a stopped leg re-enters once if its price comes back to its entry; everything exits at 15:15.",
  "kind": "builder",
  "underlying": { "type": "index", "name": "NIFTY" },
  "session": { "start": "09:15:00", "end": "15:30:00" },
  "strategy_type": { "type": "intraday" },
  "capital": { "source": "run" },
  "selection_price": "ltp",
  "on_unresolved_leg": "skip_day",
  "parameters": {
    "sl_pct": { "value": 25, "sweep": { "from": 15, "to": 40, "step": 5 } }
  },
  "timing": {
    "entry": { "at": "09:20:00" },
    "exit_time": "15:15:00",
    "no_reentry_after": "14:30:00"
  },
  "filters": {
    "dte": [0, 1, 2, 3, 4, 5, 6],
    "weekdays": null,
    "vix": null,
    "regimes": null,
    "excluded_dates": null
  },
  "legs": [
    {
      "id": "ce_short",
      "instrument": { "type": "option", "side": "CE" },
      "action": "sell",
      "lots": 1,
      "strike": { "type": "strike_type", "selection": "ATM" },
      "risk": {
        "stop_loss": { "type": "pct", "value": { "param": "sl_pct" } },
        "target": null, "trailing": null, "timed_trailing": null, "lock_and_trail": null,
        "check_on": { "type": "ltp" }
      },
      "reentry": { "on": "stop_loss", "type": "re_cost", "max_count": 1 },
      "momentum": null,
      "on_stop_loss": { "open_lazy": [] },
      "on_target": { "open_lazy": [] }
    },
    {
      "id": "pe_short",
      "instrument": { "type": "option", "side": "PE" },
      "action": "sell",
      "lots": 1,
      "strike": { "type": "strike_type", "selection": "ATM" },
      "risk": {
        "stop_loss": { "type": "pct", "value": { "param": "sl_pct" } },
        "target": null, "trailing": null, "timed_trailing": null, "lock_and_trail": null,
        "check_on": { "type": "ltp" }
      },
      "reentry": { "on": "stop_loss", "type": "re_cost", "max_count": 1 },
      "momentum": null,
      "on_stop_loss": { "open_lazy": [] },
      "on_target": { "open_lazy": [] }
    }
  ],
  "lazy_legs": [],
  "leg_settings": { "square_off": "partial", "trail_to_breakeven": null },
  "overall_risk": {
    "stop_loss": { "type": "mtm", "value_paise": -600000 },
    "target": null, "trailing": null, "lock_and_trail": null,
    "daily_limits": null, "hybrid_stop_loss": null,
    "check_on": { "type": "ltp" }
  },
  "overall_reentry": null,
  "entry": { "type": "at_time" },
  "exit_conditions": [],
  "slippage": { "pct_of_premium": 0.5 }
}"#;

const STRATEGIES: &str = "/api/v1/strategies";

fn example_a() -> Value {
    serde_json::from_str(EXAMPLE_A).unwrap()
}

fn edited(edit: impl FnOnce(&mut Value)) -> Value {
    let mut spec = example_a();
    edit(&mut spec);
    spec
}

async fn create(app: &TestApp, auth: &Auth, name: &str, spec: Value) -> Reply {
    let body = json!({"name": name, "description": "the thin slice", "spec": spec});
    app.call(Method::POST, STRATEGIES, auth, Some(body)).await
}

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

fn problems(reply: &Reply) -> Vec<(String, String)> {
    reply.body["error"]["details"]
        .as_array()
        .map(|details| {
            details
                .iter()
                .map(|d| {
                    (
                        d["path"].as_str().unwrap().to_string(),
                        d["problem"].as_str().unwrap().to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn a_strategy_is_saved_as_its_first_version_and_read_back_whole() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let created = create(&app, &alice, "straddle", example_a()).await;
    assert_eq!(created.status, 201, "{}", created.text);
    assert_eq!(created.body["version"], 1);
    let id = created.body["id"].as_str().unwrap().to_string();
    let read = app
        .call(Method::GET, &format!("{STRATEGIES}/{id}"), &alice, None)
        .await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body["name"], "straddle");
    assert_eq!(read.body["description"], "the thin slice");
    assert_eq!(read.body["latest_version"], 1);
    assert_eq!(read.body["archived"], false);
    assert_eq!(read.body["copied_from"], Value::Null);
    let versions: Vec<i64> = read.body["versions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["version"].as_i64().unwrap())
        .collect();
    assert_eq!(versions, [1]);
    let first = app
        .call(
            Method::GET,
            &format!("{STRATEGIES}/{id}/versions/1"),
            &alice,
            None,
        )
        .await;
    assert_eq!(first.status, 200);
    assert_eq!(first.body["spec"], example_a());
    assert_eq!(first.body["schema_version"], 1);
    assert!(first.body["created_ts"].as_i64().unwrap() > 0);
    let missing = app
        .call(
            Method::GET,
            &format!("{STRATEGIES}/{id}/versions/2"),
            &alice,
            None,
        )
        .await;
    assert_eq!(code(&missing), (404, Some("not_found")));
    app.stop().await;
}

#[tokio::test]
async fn a_document_the_builder_refuses_is_not_saved_and_names_each_problem() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let with_an_id = edited(|spec| spec["id"] = json!("01a1"));
    let refused = create(&app, &alice, "straddle", with_an_id).await;
    assert_eq!(code(&refused), (400, Some("validation_failed")));
    assert_eq!(
        problems(&refused),
        [("/id".to_string(), "E_UNKNOWN_FIELD".to_string())]
    );
    assert!(
        refused.body["error"]["details"][0]["message"]
            .as_str()
            .is_some()
    );
    let listed = app.call(Method::GET, STRATEGIES, &alice, None).await;
    assert_eq!(listed.body["total"], 0);
    let nameless = app
        .call(
            Method::POST,
            STRATEGIES,
            &alice,
            Some(json!({"name": " ", "spec": example_a()})),
        )
        .await;
    assert_eq!(code(&nameless), (400, Some("validation_failed")));
    assert_eq!(problems(&nameless)[0].0, "name");
    assert_eq!(
        code(&create(&app, &alice, "straddle", example_a()).await),
        (201, None)
    );
    assert_eq!(
        code(&create(&app, &alice, "straddle", example_a()).await),
        (409, Some("conflict"))
    );
    app.stop().await;
}

#[tokio::test]
async fn each_edit_is_a_new_version_and_the_old_one_stays_as_it_was() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let created = create(&app, &alice, "straddle", example_a()).await;
    let id = created.body["id"].as_str().unwrap().to_string();
    let wider = edited(|spec| spec["parameters"]["sl_pct"]["value"] = json!(30));
    let path = format!("{STRATEGIES}/{id}/versions");
    let second = app
        .call(Method::POST, &path, &alice, Some(json!({"spec": wider})))
        .await;
    assert_eq!(
        (second.status, second.body["version"].as_i64()),
        (201, Some(2))
    );
    let bad = edited(|spec| spec["schema_version"] = json!(2));
    let refused = app
        .call(Method::POST, &path, &alice, Some(json!({"spec": bad})))
        .await;
    assert_eq!(problems(&refused)[0].1, "E_SCHEMA_VERSION");
    let renamed = json!({"name": "straddle 30", "description": "wider stop", "archived": true});
    let patched = app
        .call(
            Method::PATCH,
            &format!("{STRATEGIES}/{id}"),
            &alice,
            Some(renamed),
        )
        .await;
    assert_eq!(patched.status, 200, "{}", patched.text);
    assert_eq!(
        (
            patched.body["name"].as_str(),
            patched.body["archived"].as_bool()
        ),
        (Some("straddle 30"), Some(true))
    );
    assert_eq!(patched.body["latest_version"], 2);
    let first = app
        .call(Method::GET, &format!("{path}/1"), &alice, None)
        .await;
    assert_eq!(first.body["spec"], example_a());
    let latest = app
        .call(Method::GET, &format!("{path}/2"), &alice, None)
        .await;
    assert_eq!(latest.body["spec"]["parameters"]["sl_pct"]["value"], 30);
    app.stop().await;
}

#[tokio::test]
async fn a_user_lists_their_own_strategies_and_the_admin_names_an_owner() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let bob = app.user(&admin, "bob").await;
    let kept = create(&app, &alice, "straddle", example_a()).await;
    let shelved = create(&app, &alice, "old straddle", example_a()).await;
    create(&app, &bob, "bob's", example_a()).await;
    let shelved_id = shelved.body["id"].as_str().unwrap();
    let archive = json!({"archived": true});
    app.call(
        Method::PATCH,
        &format!("{STRATEGIES}/{shelved_id}"),
        &alice,
        Some(archive),
    )
    .await;
    let alice_id = caller_of(&app, "alice").await.id;
    let kept_id: uuid::Uuid = kept.body["id"].as_str().unwrap().parse().unwrap();
    insert_run(&app, alice_id, kept_id, "October").await;
    let names = |reply: &Reply| -> Vec<(String, i64)> {
        reply.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| {
                (
                    item["name"].as_str().unwrap().to_string(),
                    item["runs"].as_i64().unwrap(),
                )
            })
            .collect()
    };
    let listed = app.call(Method::GET, STRATEGIES, &alice, None).await;
    assert_eq!(names(&listed), [("straddle".to_string(), 1)]);
    assert!(listed.body["items"][0]["updated_ts"].as_i64().unwrap() > 0);
    let all = app
        .call(
            Method::GET,
            &format!("{STRATEGIES}?archived=true"),
            &alice,
            None,
        )
        .await;
    assert_eq!(names(&all).len(), 2);
    let by_owner = format!("{STRATEGIES}?owner_id={alice_id}");
    assert_eq!(
        names(&app.call(Method::GET, &by_owner, &admin, None).await).len(),
        1
    );
    assert_eq!(
        code(&app.call(Method::GET, &by_owner, &bob, None).await),
        (404, Some("not_found"))
    );
    app.stop().await;
}

#[tokio::test]
async fn nobody_else_reads_or_changes_a_strategy_and_the_admin_only_reads_it() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let bob = app.user(&admin, "bob").await;
    let created = create(&app, &alice, "straddle", example_a()).await;
    let id = created.body["id"].as_str().unwrap().to_string();
    let one = format!("{STRATEGIES}/{id}");
    let attempts = [
        (Method::GET, one.clone(), None),
        (Method::GET, format!("{one}/versions/1"), None),
        (
            Method::PATCH,
            one.clone(),
            Some(json!({"name": "mine now"})),
        ),
        (
            Method::POST,
            format!("{one}/versions"),
            Some(json!({"spec": example_a()})),
        ),
        (Method::DELETE, one.clone(), None),
    ];
    for (method, path, body) in attempts.clone() {
        let reply = app.call(method.clone(), &path, &bob, body).await;
        assert_eq!(
            code(&reply),
            (404, Some("not_found")),
            "bob {method} {path}"
        );
    }
    for (method, path, body) in attempts {
        let reply = app.call(method.clone(), &path, &admin, body).await;
        let expected = if method == Method::GET { 200 } else { 404 };
        assert_eq!(reply.status, expected, "admin {method} {path}");
    }
    let opened: i64 = sqlx::query_scalar(
        "select count(*) from audit_events where action = 'admin_opened' and target_kind = 'strategy'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(opened, 2);
    let read = app.call(Method::GET, &one, &alice, None).await;
    assert_eq!(read.body["name"], "straddle");
    app.stop().await;
}

#[tokio::test]
async fn a_strategy_no_run_cites_is_deleted_and_one_a_run_cites_is_kept() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let unused = create(&app, &alice, "unused", example_a()).await;
    let cited = create(&app, &alice, "cited", example_a()).await;
    let unused_path = format!("{STRATEGIES}/{}", unused.body["id"].as_str().unwrap());
    assert_eq!(
        app.call(Method::DELETE, &unused_path, &alice, None)
            .await
            .status,
        204
    );
    assert_eq!(
        app.call(Method::GET, &unused_path, &alice, None)
            .await
            .status,
        404
    );
    let cited_id: uuid::Uuid = cited.body["id"].as_str().unwrap().parse().unwrap();
    insert_run(&app, caller_of(&app, "alice").await.id, cited_id, "October").await;
    let cited_path = format!("{STRATEGIES}/{cited_id}");
    let kept = app.call(Method::DELETE, &cited_path, &alice, None).await;
    assert_eq!(code(&kept), (409, Some("conflict")));
    assert_eq!(
        app.call(Method::GET, &cited_path, &alice, None)
            .await
            .status,
        200
    );
    app.stop().await;
}

#[tokio::test]
async fn validate_answers_the_warnings_and_the_resolved_document_or_the_problems() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let path = format!("{STRATEGIES}/validate");
    let unset = edited(|spec| spec["slippage"]["pct_of_premium"] = Value::Null);
    let valid = app
        .call(Method::POST, &path, &alice, Some(json!({"spec": unset})))
        .await;
    assert_eq!(valid.status, 200, "{}", valid.text);
    assert_eq!(valid.body["valid"], true);
    let warnings: Vec<&str> = valid.body["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap())
        .collect();
    assert_eq!(warnings, ["W_SLIPPAGE_UNSET"]);
    let resolved = &valid.body["resolved"];
    assert_eq!(resolved["legs"][0]["risk"]["stop_loss"]["value"], 25);
    assert!(!resolved.to_string().contains("\"param\""), "{resolved}");
    let wrong = edited(|spec| spec["timing"]["entry"] = json!({"at": "16:00:00"}));
    let refused = app
        .call(Method::POST, &path, &alice, Some(json!({"spec": wrong})))
        .await;
    assert_eq!(code(&refused), (400, Some("validation_failed")));
    assert!(!problems(&refused).is_empty());
    let schema = app
        .call(Method::GET, &format!("{STRATEGIES}/schema"), &alice, None)
        .await;
    assert_eq!(schema.status, 200);
    assert_eq!(schema.body, ssp_core::spec::schema::schema());
    app.stop().await;
}
