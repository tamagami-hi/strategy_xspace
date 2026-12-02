use super::support::{ADMIN_SHARES, GIVEN, copy_id, get};
use crate::app::{Auth, Reply, TestApp};
use crate::isolation::{World, insert_run, world};
use reqwest::Method;
use serde_json::{Value, json};
use std::collections::HashSet;
use time::Duration;

const TIED: usize = 6;

async fn at_once(app: &TestApp, auth: &Auth, path: &str, grantee: &str) -> Reply {
    app.call(
        Method::POST,
        path,
        auth,
        Some(json!({"grantee_username": grantee})),
    )
    .await
}

async fn six_at_one_instant(world: &World) {
    let app = &world.app;
    let alice = world.alice.1.id;
    app.clock.advance(Duration::seconds(5));
    let november = insert_run(app, alice, world.strategy, "November").await;
    let december = insert_run(app, alice, world.strategy, "December").await;
    let runs = [
        (world.run, "bob"),
        (november, "bob"),
        (november, "grace"),
        (december, "grace"),
    ];
    for (run, grantee) in runs {
        let path = format!("/api/v1/runs/{run}/shares");
        let reply = at_once(app, &world.alice.0, &path, grantee).await;
        assert_eq!(reply.status, 201, "{}", reply.text);
    }
    let copy = format!("/api/v1/strategies/{}/copy", world.strategy);
    for grantee in ["bob", "grace"] {
        copy_id(&at_once(app, &world.alice.0, &copy, grantee).await);
    }
}

fn items(reply: &Reply) -> Vec<Value> {
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["items"].as_array().unwrap().clone()
}

async fn every_page(
    app: &TestApp,
    auth: &Auth,
    path: &str,
    limit: usize,
    total: usize,
) -> Vec<Value> {
    let joined = if path.contains('?') { '&' } else { '?' };
    let first = format!("{path}{joined}limit={limit}");
    let mut reply = get(app, auth, &first).await;
    let mut rows = Vec::new();
    loop {
        let page = items(&reply);
        assert!(page.len() <= limit, "{}", reply.text);
        assert_eq!(page.is_empty(), total == 0, "{}", reply.text);
        assert_eq!(reply.body["total"], json!(total), "{}", reply.text);
        rows.extend(page);
        let Some(cursor) = reply.body["next_cursor"].as_str() else {
            assert_eq!(reply.body["next_cursor"], Value::Null, "{}", reply.text);
            return rows;
        };
        reply = get(app, auth, &format!("{first}&cursor={cursor}")).await;
    }
}

fn each_once_newest_first(rows: &[Value]) {
    let keys: HashSet<(String, String, String)> = rows
        .iter()
        .map(|row| {
            let text = |value: &Value| value.as_str().unwrap().to_string();
            (
                text(&row["kind"]),
                text(&row["subject"]["id"]),
                text(&row["receiver"]["id"]),
            )
        })
        .collect();
    assert_eq!(keys.len(), rows.len());
    let times: Vec<i64> = rows
        .iter()
        .map(|row| row["created_ts"].as_i64().unwrap())
        .collect();
    assert!(times.windows(2).all(|pair| pair[0] >= pair[1]), "{times:?}");
}

#[tokio::test]
async fn the_given_list_pages_newest_first_and_gives_each_row_once_through_a_tie() {
    let world = world().await;
    let app = &world.app;
    six_at_one_instant(&world).await;
    let whole = items(&get(app, &world.alice.0, &format!("{GIVEN}?limit=500")).await);
    assert_eq!(whole.len(), TIED + 1);
    let tied: HashSet<&Value> = whole[..TIED].iter().map(|row| &row["created_ts"]).collect();
    assert_eq!(tied.len(), 1);
    for limit in [1, 2, 4] {
        let paged = every_page(app, &world.alice.0, GIVEN, limit, TIED + 1).await;
        each_once_newest_first(&paged);
        assert_eq!(paged, whole, "limit {limit}");
    }
    let bobs = every_page(app, &world.bob.0, GIVEN, 2, 0).await;
    assert!(bobs.is_empty());
    world.app.stop().await;
}

#[tokio::test]
async fn the_admin_list_pages_inside_its_user_filter() {
    let world = world().await;
    let app = &world.app;
    six_at_one_instant(&world).await;
    let admin = &world.admin.0;
    let all = every_page(app, admin, ADMIN_SHARES, 3, TIED + 1).await;
    each_once_newest_first(&all);
    assert_eq!(all, items(&get(app, admin, ADMIN_SHARES).await));
    let grace = world.grace.1.id.to_string();
    let by_grace = format!("{ADMIN_SHARES}?user={grace}");
    let theirs = every_page(app, admin, &by_grace, 1, 4).await;
    each_once_newest_first(&theirs);
    assert!(theirs.iter().all(|row| row["receiver"]["id"] == grace));
    let expected: Vec<Value> = all
        .into_iter()
        .filter(|row| row["receiver"]["id"] == grace)
        .collect();
    assert_eq!(theirs, expected);
    world.app.stop().await;
}

#[tokio::test]
async fn both_lists_refuse_a_limit_or_cursor_they_did_not_give() {
    let world = world().await;
    let app = &world.app;
    let paths = [
        (&world.alice.0, GIVEN.to_string()),
        (
            &world.admin.0,
            format!("{ADMIN_SHARES}?user={}", world.grace.1.id),
        ),
        (&world.admin.0, ADMIN_SHARES.to_string()),
    ];
    for (auth, path) in paths {
        let joined = if path.contains('?') { '&' } else { '?' };
        for query in ["limit=0", "limit=501", "limit=many", "cursor=not-a-cursor"] {
            let reply = get(app, auth, &format!("{path}{joined}{query}")).await;
            assert_eq!(reply.status, 400, "{path} {query}: {}", reply.text);
        }
        let most = get(app, auth, &format!("{path}{joined}limit=500")).await;
        assert_eq!(most.status, 200, "{}", most.text);
        assert_eq!(most.body["next_cursor"], Value::Null);
    }
    world.app.stop().await;
}
