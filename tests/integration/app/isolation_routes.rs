use crate::app::{Auth, Reply, TestApp};
use crate::isolation::{World, world};
use crate::route_table::{every_route, filled};
use crate::runs::{post_run, run_body, started, strategy_of};
use crate::strategy::example_a;
use reqwest::Method;
use serde_json::{Value, json};
use time::Duration;
use uuid::Uuid;

struct Row {
    method: Method,
    path: String,
    body: Option<Value>,
    grantee_reads: bool,
    admin_reads: bool,
}

fn read(path: String, grantee_reads: bool, admin_reads: bool) -> Row {
    Row {
        method: Method::GET,
        path,
        body: None,
        grantee_reads,
        admin_reads,
    }
}

fn write(method: Method, path: String, body: Value) -> Row {
    Row {
        method,
        path,
        body: Some(body),
        grantee_reads: false,
        admin_reads: false,
    }
}

async fn analysed(world: &World) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, kind, automatic, \
         parameters, seed, status, output_path) values ($1, $2, 'run', array[$3]::uuid[], \
         'full', true, '{}', 1, 'done', 'unused')",
    )
    .bind(id)
    .bind(world.alice.1.id)
    .bind(world.run)
    .execute(&world.app.pool)
    .await
    .unwrap();
    id
}

fn table(world: &World, analysis: Uuid) -> Vec<Row> {
    let strategy = format!("/api/v1/strategies/{}", world.strategy);
    let analysis = format!("/api/v1/analyses/{analysis}");
    let run = format!("/api/v1/runs/{}", world.run);
    let grantee = world.grace.1.id;
    let mut rows = vec![
        read(strategy.clone(), false, true),
        read(format!("{strategy}/versions/1"), false, true),
        read(run.clone(), true, true),
        read(format!("{run}/shares"), false, false),
        read(analysis.clone(), true, true),
    ];
    for result in ["metrics", "daily", "trades", "fills", "equity", "events"] {
        rows.push(read(format!("{run}/{result}"), true, true));
    }
    rows.push(read(format!("{run}/adjustments"), true, true));
    rows.extend([
        write(Method::PATCH, strategy.clone(), json!({"name": "taken"})),
        write(Method::DELETE, strategy.clone(), json!({})),
        write(
            Method::DELETE,
            format!("{strategy}?results=true"),
            json!({}),
        ),
        write(Method::DELETE, analysis, json!({})),
        write(
            Method::POST,
            format!("{strategy}/versions"),
            json!({"spec": example_a()}),
        ),
        write(
            Method::POST,
            format!("{strategy}/copy"),
            json!({"grantee_username": "bob"}),
        ),
        write(Method::DELETE, run.clone(), json!({})),
        write(Method::POST, format!("{run}/cancel"), json!({})),
        write(
            Method::POST,
            format!("{run}/adjustments"),
            json!({"settings": {"slippage_pct_ppb": 1_000}}),
        ),
        write(
            Method::POST,
            format!("{run}/shares"),
            json!({"grantee_username": "bob"}),
        ),
        write(Method::DELETE, format!("{run}/shares/{grantee}"), json!({})),
    ]);
    rows
}

async fn ask(app: &TestApp, auth: &Auth, row: &Row) -> Reply {
    app.clock.advance(Duration::seconds(3));
    app.call(row.method.clone(), &row.path, auth, row.body.clone())
        .await
}

fn refused(reply: &Reply, who: &str, row: &Row) {
    let at = format!("{who}: {} {}: {}", row.method, row.path, reply.text);
    assert_eq!(reply.status, 404, "{at}");
    assert_eq!(reply.body["error"]["code"], "not_found", "{at}");
}

fn answered(reply: &Reply, who: &str, row: &Row) {
    let at = format!("{who}: {} {}: {}", row.method, row.path, reply.text);
    assert!(![403, 404].contains(&reply.status), "{at}");
}

async fn held(world: &World) -> (i64, i64, i64, i64, i64, String) {
    sqlx::query_as(
        "select (select count(*) from strategies), (select count(*) from strategy_versions), \
         (select count(*) from shares), (select count(*) from runs), \
         (select count(*) from analyses), (select name from strategies where id = $1)",
    )
    .bind(world.strategy)
    .fetch_one(&world.app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn every_user_route_answers_the_owner_grantee_stranger_and_admin_as_the_table_says() {
    let world = world().await;
    let analysis = analysed(&world).await;
    let before = held(&world).await;
    for row in table(&world, analysis) {
        refused(&ask(&world.app, &world.bob.0, &row).await, "stranger", &row);
        let reply = ask(&world.app, &world.grace.0, &row).await;
        match row.grantee_reads {
            true => answered(&reply, "grantee", &row),
            false => refused(&reply, "grantee", &row),
        }
        let reply = ask(&world.app, &world.admin.0, &row).await;
        match row.admin_reads {
            true => answered(&reply, "admin", &row),
            false => refused(&reply, "admin", &row),
        }
        if row.method == Method::GET {
            answered(&ask(&world.app, &world.alice.0, &row).await, "owner", &row);
        }
    }
    assert_eq!(held(&world).await, before);
    world.app.stop().await;
}

#[tokio::test]
async fn a_list_shows_a_stranger_none_of_another_users_rows() {
    let world = world().await;
    let (strategy, run) = (world.strategy.to_string(), world.run.to_string());
    for path in [
        "/api/v1/strategies",
        "/api/v1/runs",
        "/api/v1/shared",
        "/api/v1/jobs",
    ] {
        let reply = world.app.call(Method::GET, path, &world.bob.0, None).await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.text);
        assert!(!reply.text.contains(&strategy), "{path}: {}", reply.text);
        assert!(!reply.text.contains(&run), "{path}: {}", reply.text);
    }
    let shared = world
        .app
        .call(Method::GET, "/api/v1/shared", &world.grace.0, None)
        .await;
    assert!(shared.text.contains(&run), "{}", shared.text);
    world.app.stop().await;
}

#[tokio::test]
async fn a_run_of_another_users_strategy_is_not_found_for_anyone_but_its_owner() {
    let app = started().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let bob = app.user(&admin, "bob").await;
    let strategy = strategy_of(&app, &alice, "straddle", "NIFTY").await;
    let body = run_body(strategy, "2026-09-01", "2026-10-29");
    for auth in [&bob, &admin] {
        let refused = post_run(&app, auth, body.clone()).await;
        assert_eq!(refused.status, 404, "{}", refused.text);
    }
    assert_eq!(post_run(&app, &alice, body).await.status, 202);
    app.stop().await;
}

fn the_session_for<'a>(path: &str, admin: &'a Auth, user: &'a Auth) -> &'a Auth {
    if path.starts_with("/api/v1/admin") {
        admin
    } else {
        user
    }
}

fn changes_state(verb: &str, path: &str) -> bool {
    verb != "GET" && !path.ends_with("/login")
}

#[tokio::test]
async fn every_change_refuses_a_missing_token_and_another_session_s() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "ann").await;
    let mut checked = 0;
    for (verb, template) in every_route() {
        if !changes_state(verb, template) {
            continue;
        }
        let path = filled(template);
        let auth = the_session_for(&path, &admin, &user);
        let other = if auth.csrf == admin.csrf {
            &user
        } else {
            &admin
        };
        let mut wrong = auth.clone();
        wrong.csrf = other.csrf.clone();
        for attempt in [auth.without_csrf(), wrong] {
            app.clock.advance(Duration::seconds(3));
            let method = Method::from_bytes(verb.as_bytes()).unwrap();
            let reply = app.call(method, &path, &attempt, Some(json!({}))).await;
            let at = format!("{verb} {path}: {}", reply.text);
            assert_eq!(reply.status, 403, "{at}");
            assert_eq!(reply.body["error"]["code"], "csrf", "{at}");
        }
        checked += 1;
    }
    assert!(checked >= 37, "{checked} routes checked");
    app.stop().await;
}

#[tokio::test]
async fn a_copy_gives_its_receiver_a_strategy_of_its_own_and_nothing_of_the_source() {
    let world = world().await;
    let path = format!("/api/v1/strategies/{}/copy", world.strategy);
    let body = json!({"grantee_username": "bob"});
    let copied = world
        .app
        .call(Method::POST, &path, &world.alice.0, Some(body))
        .await;
    assert_eq!(copied.status, 201, "{}", copied.text);
    let copy: Uuid = copied.body["strategy_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let own = format!("/api/v1/strategies/{copy}");
    let bob = &world.bob.0;
    assert_eq!(
        world.app.call(Method::GET, &own, bob, None).await.status,
        200
    );
    let source = format!("/api/v1/strategies/{}", world.strategy);
    let refused = world.app.call(Method::GET, &source, bob, None).await;
    assert_eq!(refused.status, 404, "{}", refused.text);
    let alice = &world.alice.0;
    let theirs = world.app.call(Method::GET, &own, alice, None).await;
    assert_eq!(theirs.status, 404, "{}", theirs.text);
    world.app.stop().await;
}
