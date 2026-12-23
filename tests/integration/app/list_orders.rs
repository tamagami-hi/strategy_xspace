use crate::app::{Auth, Reply, TestApp};
use crate::isolation::{World, caller_of, insert_run, insert_strategy, world};
use reqwest::Method;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::BTreeSet;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const FIRST: OffsetDateTime = datetime!(2026-10-05 10:00 +05:30);
const MINUTES_APART: [i64; 5] = [0, 1, 1, 1, 2];
const LISTS: [&str; 4] = [
    "/api/v1/runs",
    "/api/v1/sweeps",
    "/api/v1/strategies",
    "/api/v1/shared",
];

struct Lister {
    world: World,
    cara: Auth,
    id: Uuid,
    strategy: Uuid,
}

async fn lister() -> Lister {
    let world = world().await;
    let cara = world.app.user(&world.admin.0, "cara").await;
    let id = caller_of(&world.app, "cara").await.id;
    let strategy = world.strategy;
    Lister {
        world,
        cara,
        id,
        strategy,
    }
}

async fn made_at(pool: &PgPool, table: &str, id: Uuid, at: OffsetDateTime) {
    let update = format!("update {table} set created_at = $2 where id = $1");
    sqlx::query(sqlx::AssertSqlSafe(update))
        .bind(id)
        .bind(at)
        .execute(pool)
        .await
        .unwrap();
}

async fn swept(pool: &PgPool, owner: Uuid, strategy: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, search, \
         parameters, objective, run_fields, trials_total, trials_done, status) \
         values ($1, $2, $3, 1, 'grid', 'grid', '{}', 'net_pnl', '{}', 1, 1, 'done')",
    )
    .bind(id)
    .bind(owner)
    .bind(strategy)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn shared(lister: &Lister, name: &str, at: OffsetDateTime) -> Uuid {
    let (app, owner) = (&lister.world.app, lister.world.alice.1.id);
    let run = insert_run(app, owner, lister.strategy, name).await;
    let share = Uuid::now_v7();
    sqlx::query(
        "insert into shares (id, run_id, owner_id, grantee_id, created_at) \
         values ($1, $2, $3, $4, $5)",
    )
    .bind(share)
    .bind(run)
    .bind(owner)
    .bind(lister.id)
    .bind(at)
    .execute(&app.pool)
    .await
    .unwrap();
    run
}

async fn row(lister: &Lister, list: &str, name: &str, at: OffsetDateTime) -> String {
    let app = &lister.world.app;
    let (table, id) = match list {
        "/api/v1/runs" => (
            "runs",
            insert_run(app, lister.id, lister.strategy, name).await,
        ),
        "/api/v1/sweeps" => ("sweeps", swept(&app.pool, lister.id, lister.strategy).await),
        "/api/v1/strategies" => ("strategies", insert_strategy(app, lister.id, name).await),
        _ => return shared(lister, name, at).await.to_string(),
    };
    made_at(&app.pool, table, id, at).await;
    id.to_string()
}

async fn rows(lister: &Lister, list: &str) -> Vec<String> {
    let mut oldest_first = Vec::new();
    for (index, minutes) in MINUTES_APART.iter().enumerate() {
        let at = FIRST + Duration::minutes(*minutes);
        oldest_first.push(row(lister, list, &format!("Row {index}"), at).await);
    }
    oldest_first
}

fn ids(page: &Value) -> Vec<String> {
    let items = page["items"].as_array().unwrap_or_else(|| panic!("{page}"));
    let id = |item: &Value| item.get("run_id").or(item.get("id")).cloned();
    items
        .iter()
        .map(|item| id(item).unwrap().as_str().unwrap().to_string())
        .collect()
}

async fn asked(lister: &Lister, path: &str) -> Reply {
    let app: &TestApp = &lister.world.app;
    app.call(Method::GET, path, &lister.cara, None).await
}

async fn read(lister: &Lister, path: &str) -> Value {
    let reply = asked(lister, path).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text);
    reply.body
}

async fn walked(lister: &Lister, path: &str) -> Vec<String> {
    let mut page = read(lister, path).await;
    let mut found = ids(&page);
    while let Some(cursor) = page["next_cursor"].as_str() {
        page = read(lister, &format!("{path}&cursor={cursor}")).await;
        found.extend(ids(&page));
    }
    found
}

fn reversed(ids: &[String]) -> Vec<String> {
    ids.iter().rev().cloned().collect()
}

#[tokio::test]
async fn each_list_answers_newest_first_and_a_row_made_between_two_pages_moves_neither() {
    let lister = lister().await;
    for list in LISTS {
        let oldest_first = rows(&lister, list).await;
        let newest_first = reversed(&oldest_first);
        let path = format!("{list}?order=newest&limit=2");
        assert_eq!(walked(&lister, &path).await, newest_first, "{list}");
        let first = read(&lister, &path).await;
        assert_eq!(first["total"], MINUTES_APART.len(), "{list}");
        let later = FIRST + Duration::hours(1);
        let newest = row(&lister, list, "Row made between", later).await;
        let cursor = first["next_cursor"].as_str().unwrap();
        let second = read(&lister, &format!("{path}&cursor={cursor}")).await;
        assert_eq!(ids(&second), newest_first[2..4], "{list}");
        assert_eq!(ids(&read(&lister, &path).await)[0], newest, "{list}");
    }
    lister.world.app.stop().await;
}

#[tokio::test]
async fn without_an_order_each_list_answers_oldest_first_with_the_fields_it_had() {
    let lister = lister().await;
    let run_fields = [
        "date_from",
        "date_to",
        "days_done",
        "days_total",
        "id",
        "metrics",
        "name",
        "status",
        "strategy",
    ];
    let strategy_fields = [
        "archived",
        "copied_from",
        "id",
        "latest_version",
        "name",
        "runs",
        "underlyings",
        "updated_ts",
    ];
    for list in LISTS {
        let oldest_first = rows(&lister, list).await;
        let path = format!("{list}?limit=2");
        assert_eq!(walked(&lister, &path).await, oldest_first, "{list}");
        let oldest = format!("{list}?order=oldest&limit=2");
        assert_eq!(walked(&lister, &oldest).await, oldest_first, "{list}");
        let page = read(&lister, &path).await;
        let held: BTreeSet<&str> = page["items"][0]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        match list {
            "/api/v1/runs" => assert_eq!(held, BTreeSet::from(run_fields)),
            "/api/v1/strategies" => assert_eq!(held, BTreeSet::from(strategy_fields)),
            _ => {}
        }
    }
    lister.world.app.stop().await;
}

#[tokio::test]
async fn an_ordered_list_says_when_each_row_was_made_and_a_run_how_it_read_its_data() {
    let lister = lister().await;
    let made = FIRST.unix_timestamp() * 1000;
    for list in ["/api/v1/runs", "/api/v1/sweeps", "/api/v1/strategies"] {
        row(&lister, list, "October", FIRST).await;
        for order in ["newest", "oldest"] {
            let page = read(&lister, &format!("{list}?order={order}")).await;
            assert_eq!(page["items"][0]["created_ts"], made, "{list}: {page}");
        }
    }
    let page = read(&lister, "/api/v1/runs?order=newest").await;
    let run = page["items"][0].as_object().unwrap();
    assert_eq!(run["data_mode"], "per_second");
    for unset in ["started_ts", "finished_ts"] {
        assert_eq!(run.get(unset), Some(&Value::Null), "{unset}: {page}");
    }
    lister.world.app.stop().await;
}

#[tokio::test]
async fn a_cursor_is_refused_by_the_order_that_did_not_give_it_and_so_is_an_unknown_order() {
    let lister = lister().await;
    for list in LISTS {
        rows(&lister, list).await;
        for (given, sent) in [("newest", "oldest"), ("oldest", "newest")] {
            let page = read(&lister, &format!("{list}?order={given}&limit=2")).await;
            let cursor = page["next_cursor"].as_str().unwrap();
            let path = format!("{list}?order={sent}&limit=2&cursor={cursor}");
            let refused = asked(&lister, &path).await;
            assert_eq!(refused.status, 400, "{path}: {}", refused.text);
            assert_eq!(refused.body["error"]["code"], "validation_failed");
        }
        let unknown = asked(&lister, &format!("{list}?order=sideways")).await;
        assert_eq!(unknown.status, 400, "{list}: {}", unknown.text);
    }
    lister.world.app.stop().await;
}

#[tokio::test]
async fn runs_and_strategies_are_found_by_a_part_of_a_name_in_any_case() {
    let lister = lister().await;
    for name in ["Morning straddle 50%", "Evening strangle"] {
        row(&lister, "/api/v1/runs", name, FIRST).await;
        row(&lister, "/api/v1/strategies", name, FIRST).await;
    }
    for list in ["/api/v1/runs", "/api/v1/strategies"] {
        let found = read(&lister, &format!("{list}?q=EVENING")).await;
        assert_eq!(found["total"], 1, "{list}: {found}");
        assert_eq!(found["items"][0]["name"], "Evening strangle", "{list}");
        let literal = read(&lister, &format!("{list}?q=50%25")).await;
        assert_eq!(literal["total"], 1, "{list}: {literal}");
        let none = read(&lister, &format!("{list}?q=condor")).await;
        assert_eq!(none["items"], json!([]), "{list}");
        assert_eq!(none["total"], 0, "{list}");
        assert_eq!(read(&lister, list).await["total"], 2, "{list}");
    }
    let by_strategy = read(&lister, "/api/v1/runs?q=straddle").await;
    assert_eq!(by_strategy["total"], 2, "{by_strategy}");
    lister.world.app.stop().await;
}
