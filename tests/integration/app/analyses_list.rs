use crate::app::{Auth, START, TestApp};
use crate::isolation::{World, insert_run, world};
use reqwest::Method;
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const LIST: &str = "/api/v1/analyses";

struct Made<'a> {
    owner: Uuid,
    subject_kind: &'a str,
    subjects: Vec<Uuid>,
    kind: &'a str,
    minutes: i64,
}

async fn made(app: &TestApp, made: Made<'_>) -> Uuid {
    let id = Uuid::now_v7();
    let created = START + Duration::minutes(made.minutes);
    sqlx::query(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, kind, automatic, \
         parameters, seed, status, output_path, created_at) values ($1, $2, $3, $4, $5, \
         false, '{}', 1, 'queued', $6, $7)",
    )
    .bind(id)
    .bind(made.owner)
    .bind(made.subject_kind)
    .bind(&made.subjects)
    .bind(made.kind)
    .bind(format!("unused/{id}"))
    .bind(created)
    .execute(&app.pool)
    .await
    .unwrap();
    id
}

async fn finished(app: &TestApp, id: Uuid, at: OffsetDateTime) {
    sqlx::query("update analyses set status = 'done', finished_at = $2 where id = $1")
        .bind(id)
        .bind(at)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn sweep_of(world: &World, name: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, search, \
         parameters, objective, run_fields, trials_total, trials_done, status) \
         values ($1, $2, $3, 1, 'grid', 'grid', '{}', 'net_pnl', $4, 1, 1, 'done')",
    )
    .bind(id)
    .bind(world.alice.1.id)
    .bind(world.strategy)
    .bind(json!({ "name": name }))
    .execute(&world.app.pool)
    .await
    .unwrap();
    id
}

async fn listed(app: &TestApp, auth: &Auth, query: &str) -> Value {
    let reply = app
        .call(Method::GET, &format!("{LIST}{query}"), auth, None)
        .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

fn ids(page: &Value) -> Vec<String> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap().to_string())
        .collect()
}

fn texts(ids: &[Uuid]) -> Vec<String> {
    ids.iter().map(Uuid::to_string).collect()
}

struct Spread {
    shared: Uuid,
    own: Uuid,
    compared: Uuid,
    swept: Uuid,
    bobs: Uuid,
    second: Uuid,
}

async fn spread(world: &World) -> Spread {
    let app = &world.app;
    let alice = world.alice.1.id;
    let bob = world.bob.1.id;
    let second = insert_run(app, alice, world.strategy, "November").await;
    let sweep = sweep_of(world, "the strike sweep").await;
    let bobs_strategy = crate::isolation::insert_strategy(app, bob, "bob's").await;
    let bobs_run = insert_run(app, bob, bobs_strategy, "bob's run").await;
    let one = |kind, subjects, minutes| Made {
        owner: alice,
        subject_kind: kind,
        subjects,
        kind: "full",
        minutes,
    };
    let shared = made(app, one("run", vec![world.run], 1)).await;
    let own = made(app, one("run", vec![second], 2)).await;
    let compared = made(app, one("compare", vec![world.run, second], 3)).await;
    let swept = made(app, one("sweep", vec![sweep], 4)).await;
    let bobs = made(
        app,
        Made {
            owner: bob,
            subject_kind: "run",
            subjects: vec![bobs_run],
            kind: "regimes",
            minutes: 5,
        },
    )
    .await;
    Spread {
        shared,
        own,
        compared,
        swept,
        bobs,
        second,
    }
}

#[tokio::test]
async fn the_owner_lists_their_analyses_newest_first_with_each_subject_named_and_its_times() {
    let world = world().await;
    let spread = spread(&world).await;
    let done_at = START + Duration::minutes(9);
    finished(&world.app, spread.shared, done_at).await;
    let page = listed(&world.app, &world.alice.0, "").await;
    let expected = [spread.swept, spread.compared, spread.own, spread.shared];
    assert_eq!(ids(&page), texts(&expected));
    assert_eq!(page["total"], 4);
    assert_eq!(page["next_cursor"], Value::Null);
    let items = page["items"].as_array().unwrap();
    assert_eq!(items[0]["subject_kind"], "sweep");
    assert_eq!(items[0]["subjects"][0]["name"], "the strike sweep");
    assert_eq!(items[1]["subject_kind"], "compare");
    let names: Vec<&Value> = items[1]["subjects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|subject| &subject["name"])
        .collect();
    assert_eq!(names, [&json!("October"), &json!("November")]);
    assert_eq!(items[1]["subjects"][1]["id"], spread.second.to_string());
    let oldest = &items[3];
    assert_eq!(oldest["kind"], "full");
    assert_eq!(oldest["status"], "done");
    assert_eq!(oldest["owner"]["username"], "alice");
    assert_eq!(oldest["adjustment_id"], Value::Null);
    let created = START + Duration::minutes(1);
    let millis = |at: OffsetDateTime| (at.unix_timestamp_nanos() / 1_000_000) as i64;
    assert_eq!(oldest["created_ts"], millis(created));
    assert_eq!(oldest["finished_ts"], millis(done_at));
    assert_eq!(items[2]["finished_ts"], Value::Null);
    world.app.stop().await;
}

#[tokio::test]
async fn a_sweep_without_a_name_reads_by_its_strategy_and_version() {
    let world = world().await;
    let sweep = sweep_of(&world, "").await;
    let alice = world.alice.1.id;
    let shape = Made {
        owner: alice,
        subject_kind: "sweep",
        subjects: vec![sweep],
        kind: "validation",
        minutes: 1,
    };
    made(&world.app, shape).await;
    let page = listed(&world.app, &world.alice.0, "").await;
    let name = &page["items"][0]["subjects"][0]["name"];
    assert_eq!(name, "straddle, version 1");
    world.app.stop().await;
}

#[tokio::test]
async fn a_grantee_lists_a_shared_runs_analyses_and_no_other_of_the_owners() {
    let world = world().await;
    let spread = spread(&world).await;
    let page = listed(&world.app, &world.grace.0, "").await;
    assert_eq!(ids(&page), texts(&[spread.shared]));
    assert_eq!(page["total"], 1);
    assert_eq!(page["items"][0]["owner"]["username"], "alice");
    assert_eq!(page["items"][0]["subjects"][0]["name"], "October");
    let grantee = world.grace.1.id;
    let withdraw = format!("/api/v1/runs/{}/shares/{grantee}", world.run);
    let withdrawn = world
        .app
        .call(Method::DELETE, &withdraw, &world.alice.0, None)
        .await;
    assert_eq!(withdrawn.status, 204, "{}", withdrawn.text);
    let after = listed(&world.app, &world.grace.0, "").await;
    assert_eq!(ids(&after), Vec::<String>::new());
    world.app.stop().await;
}

#[tokio::test]
async fn a_compare_reaches_a_grantee_only_when_both_its_runs_are_shared_with_them() {
    let world = world().await;
    let spread = spread(&world).await;
    let shares = format!("/api/v1/runs/{}/shares", spread.second);
    let body = json!({"grantee_username": "grace"});
    let shared = world
        .app
        .call(Method::POST, &shares, &world.alice.0, Some(body))
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    let page = listed(&world.app, &world.grace.0, "").await;
    let expected = [spread.compared, spread.own, spread.shared];
    assert_eq!(ids(&page), texts(&expected));
    world.app.stop().await;
}

#[tokio::test]
async fn a_stranger_and_the_admin_list_none_of_another_users_analyses() {
    let world = world().await;
    let spread = spread(&world).await;
    let bobs = listed(&world.app, &world.bob.0, "").await;
    assert_eq!(ids(&bobs), texts(&[spread.bobs]));
    assert_eq!(bobs["items"][0]["subjects"][0]["name"], "bob's run");
    let admins = listed(&world.app, &world.admin.0, "").await;
    assert_eq!(ids(&admins), Vec::<String>::new());
    assert_eq!(admins["total"], 0);
    for page in [&bobs, &admins] {
        let text = page.to_string();
        for alices in [spread.shared, spread.own, spread.compared, spread.swept] {
            assert!(!text.contains(&alices.to_string()), "{text}");
        }
        assert!(!text.contains(&world.run.to_string()), "{text}");
    }
    world.app.stop().await;
}

#[tokio::test]
async fn the_list_pages_newest_first_and_refuses_a_bad_limit_or_cursor() {
    let world = world().await;
    let spread = spread(&world).await;
    let first = listed(&world.app, &world.alice.0, "?limit=3").await;
    assert_eq!(
        ids(&first),
        texts(&[spread.swept, spread.compared, spread.own])
    );
    assert_eq!(first["total"], 4);
    let cursor = first["next_cursor"].as_str().unwrap();
    let rest = listed(
        &world.app,
        &world.alice.0,
        &format!("?limit=3&cursor={cursor}"),
    )
    .await;
    assert_eq!(ids(&rest), texts(&[spread.shared]));
    assert_eq!(rest["next_cursor"], Value::Null);
    for query in ["?limit=0", "?limit=501", "?cursor=not-one-of-ours"] {
        let path = format!("{LIST}{query}");
        let reply = world
            .app
            .call(Method::GET, &path, &world.alice.0, None)
            .await;
        assert_eq!(reply.status, 400, "{query}: {}", reply.text);
    }
    world.app.stop().await;
}
