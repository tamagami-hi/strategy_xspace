use crate::app::{Auth, START, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::db::caller::{self, Caller, ReadAs};
use ssp_app::db::shares::{self, ShareError};
use uuid::Uuid;

pub struct World {
    pub app: TestApp,
    pub alice: (Auth, Caller),
    pub bob: (Auth, Caller),
    pub grace: (Auth, Caller),
    pub admin: (Auth, Caller),
    pub strategy: Uuid,
    pub run: Uuid,
}

pub async fn caller_of(app: &TestApp, username: &str) -> Caller {
    let (id, email, role): (Uuid, String, String) =
        sqlx::query_as("select id, email, role from users where username = $1")
            .bind(username)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    Caller {
        id,
        username: username.to_string(),
        admin: role == "admin",
        access_email: email,
        address: None,
    }
}

pub async fn insert_strategy(app: &TestApp, owner: Uuid, name: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into strategies (id, owner_id, name, latest_version, archived) \
         values ($1, $2, $3, 1, false)",
    )
    .bind(id)
    .bind(owner)
    .bind(name)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into strategy_versions (strategy_id, version, owner_id, created_by, spec, \
         schema_version) values ($1, 1, $2, $2, '{}', 1)",
    )
    .bind(id)
    .bind(owner)
    .execute(&app.pool)
    .await
    .unwrap();
    id
}

pub async fn insert_run(app: &TestApp, owner: Uuid, strategy: Uuid, name: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into runs (id, owner_id, strategy_id, strategy_version, name, date_from, \
         date_to, data_mode, fill_model, status, metrics) values ($1, $2, $3, 1, $4, \
         '2026-10-01', '2026-10-29', 'per_second', 'next_touch', 'done', $5)",
    )
    .bind(id)
    .bind(owner)
    .bind(strategy)
    .bind(name)
    .bind(json!({"net_pnl_paise": 1234}))
    .execute(&app.pool)
    .await
    .unwrap();
    id
}

pub async fn world() -> World {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let bob = app.user(&admin, "bob").await;
    let grace = app.user(&admin, "grace").await;
    let alice_caller = caller_of(&app, "alice").await;
    let strategy = insert_strategy(&app, alice_caller.id, "straddle").await;
    let run = insert_run(&app, alice_caller.id, strategy, "October").await;
    let shared = app
        .call(
            Method::POST,
            &format!("/api/v1/runs/{run}/shares"),
            &alice,
            Some(json!({"grantee_username": "grace"})),
        )
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    World {
        alice: (alice, alice_caller),
        bob: (bob, caller_of(&app, "bob").await),
        grace: (grace, caller_of(&app, "grace").await),
        admin: (admin, caller_of(&app, "admin").await),
        app,
        strategy,
        run,
    }
}

#[tokio::test]
async fn each_check_answers_the_owner_the_grantee_and_the_admin_as_the_sharing_table_says() {
    let world = world().await;
    let pool = &world.app.pool;
    let rows = [
        (
            &world.alice.1,
            Some(ReadAs::Owner),
            Some(ReadAs::Owner),
            true,
        ),
        (&world.bob.1, None, None, false),
        (&world.grace.1, None, Some(ReadAs::Grantee), false),
        (
            &world.admin.1,
            Some(ReadAs::Admin),
            Some(ReadAs::Admin),
            false,
        ),
    ];
    for (who, strategy_read, run_read, writes) in rows {
        let name = &who.username;
        let strategy = caller::strategy(pool, who, world.strategy, START)
            .await
            .unwrap();
        assert_eq!(strategy, strategy_read, "{name} reading the strategy");
        let run = caller::run(pool, who, world.run, START).await.unwrap();
        assert_eq!(run, run_read, "{name} reading the run");
        assert_eq!(
            caller::owns_strategy(pool, who, world.strategy)
                .await
                .unwrap(),
            writes,
            "{name} writing the strategy"
        );
        assert_eq!(
            caller::owns_run(pool, who, world.run).await.unwrap(),
            writes,
            "{name} writing the run"
        );
        assert_eq!(
            run.is_some_and(ReadAs::may_write),
            writes,
            "{name} may_write"
        );
        let listed = shares::list(pool, who, world.run).await.unwrap();
        assert_eq!(listed.is_some(), writes, "{name} listing the shares");
        let shared = shares::share(pool, who, world.run, "grace", START).await;
        if writes {
            assert!(shared.is_ok(), "{name} sharing: {shared:?}");
        } else {
            assert!(
                matches!(shared, Err(ShareError::NotFound)),
                "{name}: {shared:?}"
            );
        }
    }
    let missing = Uuid::now_v7();
    for who in [&world.alice.1, &world.admin.1] {
        assert_eq!(
            caller::strategy(pool, who, missing, START).await.unwrap(),
            None
        );
        assert_eq!(caller::run(pool, who, missing, START).await.unwrap(), None);
    }
    world.app.stop().await;
}

#[tokio::test]
async fn only_the_admin_names_another_owner_for_a_list() {
    let world = world().await;
    let (alice, bob, admin) = (&world.alice.1, &world.bob.1, &world.admin.1);
    assert_eq!(caller::list_owner(alice, None), Some(alice.id));
    assert_eq!(caller::list_owner(alice, Some(alice.id)), Some(alice.id));
    assert_eq!(caller::list_owner(alice, Some(bob.id)), None);
    assert_eq!(caller::list_owner(admin, Some(bob.id)), Some(bob.id));
    assert_eq!(caller::list_owner(admin, None), Some(admin.id));
    world.app.stop().await;
}

#[tokio::test]
async fn the_admin_opening_another_users_strategy_or_run_is_audited_naming_whose() {
    let world = world().await;
    let pool = &world.app.pool;
    caller::strategy(pool, &world.alice.1, world.strategy, START)
        .await
        .unwrap();
    caller::run(pool, &world.grace.1, world.run, START)
        .await
        .unwrap();
    caller::strategy(pool, &world.admin.1, world.strategy, START)
        .await
        .unwrap();
    caller::run(pool, &world.admin.1, world.run, START)
        .await
        .unwrap();
    let events: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "select actor_username, target_kind, target_id, detail->>'owner' from audit_events \
         where action = 'admin_opened' order by id",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let alice = Some("alice".to_string());
    assert_eq!(
        events,
        [
            (
                "admin".into(),
                "strategy".into(),
                world.strategy.to_string(),
                alice.clone()
            ),
            ("admin".into(), "run".into(), world.run.to_string(), alice),
        ]
    );
    world.app.stop().await;
}

async fn call(
    world: &World,
    auth: &Auth,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let reply = world.app.call(method, path, auth, body).await;
    (reply.status, reply.body)
}

#[tokio::test]
async fn the_share_routes_answer_the_owner_and_404_to_everyone_else() {
    let world = world().await;
    let shares_path = format!("/api/v1/runs/{}/shares", world.run);
    let alice = &world.alice.0;
    let again = json!({"grantee_username": "grace"});
    let (status, body) = call(&world, alice, Method::POST, &shares_path, Some(again)).await;
    assert_eq!(status, 200);
    assert_eq!(body["grantee"]["username"], "grace");
    assert_eq!(body["grantee"]["id"], world.grace.1.id.to_string());
    assert!(body["created_ts"].as_i64().unwrap() > 0);
    let (status, body) = call(&world, alice, Method::GET, &shares_path, None).await;
    assert_eq!(status, 200);
    let names: Vec<&str> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["grantee"]["username"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["grace"]);
    for other in [&world.bob.0, &world.grace.0, &world.admin.0] {
        let (status, body) = call(&world, other, Method::GET, &shares_path, None).await;
        assert_eq!(
            (status, body["error"]["code"].as_str()),
            (404, Some("not_found"))
        );
        let to_bob = json!({"grantee_username": "bob"});
        let (status, _) = call(&world, other, Method::POST, &shares_path, Some(to_bob)).await;
        assert_eq!(status, 404);
        let one = format!("{shares_path}/{}", world.grace.1.id);
        assert_eq!(call(&world, other, Method::DELETE, &one, None).await.0, 404);
    }
    let nobody = json!({"grantee_username": "nobody"});
    assert_eq!(
        call(&world, alice, Method::POST, &shares_path, Some(nobody))
            .await
            .0,
        404
    );
    let herself = json!({"grantee_username": "alice"});
    let (status, body) = call(&world, alice, Method::POST, &shares_path, Some(herself)).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (400, Some("validation_failed"))
    );
    let garbled = "/api/v1/runs/not-a-uuid/shares";
    assert_eq!(call(&world, alice, Method::GET, garbled, None).await.0, 404);
    world.app.stop().await;
}

#[tokio::test]
async fn a_withdrawn_share_closes_the_run_to_its_grantee_again() {
    let world = world().await;
    let grace = &world.grace.0;
    let (status, body) = call(&world, grace, Method::GET, "/api/v1/shared", None).await;
    assert_eq!(status, 200);
    let item = &body["items"][0];
    assert_eq!(item["run_id"], world.run.to_string());
    assert_eq!(item["name"], "October");
    assert_eq!(item["owner"]["username"], "alice");
    assert_eq!(item["strategy_name"], "straddle");
    assert_eq!(item["metrics"], json!({"net_pnl_paise": 1234}));
    assert_eq!(body["total"], 1);
    let (_, empty) = call(&world, &world.bob.0, Method::GET, "/api/v1/shared", None).await;
    assert_eq!(empty["items"], json!([]));
    let one = format!("/api/v1/runs/{}/shares/{}", world.run, world.grace.1.id);
    assert_eq!(
        call(&world, &world.alice.0, Method::DELETE, &one, None)
            .await
            .0,
        204
    );
    assert_eq!(
        call(&world, &world.alice.0, Method::DELETE, &one, None)
            .await
            .0,
        404
    );
    let (_, after) = call(&world, grace, Method::GET, "/api/v1/shared", None).await;
    assert_eq!(after["items"], json!([]));
    let pool = &world.app.pool;
    assert_eq!(
        caller::run(pool, &world.grace.1, world.run, START)
            .await
            .unwrap(),
        None
    );
    world.app.stop().await;
}
