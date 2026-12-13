use crate::app::{Reply, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;

const EVENTS: &str = "/api/v1/admin/market-events";

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

fn fixture(kind: &str, name: &str) -> Value {
    json!({"date": "2026-10-31", "kind": kind, "description": name, "source": "scripted fixture"})
}

async fn audit(app: &TestApp, action: &str) -> Vec<(String, Value)> {
    sqlx::query_as("select target_id, detail from audit_events where action = $1 order by id")
        .bind(action)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn event_rows_are_unseeded_entered_with_provenance_and_removed_with_exact_audits() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let empty = app.call(Method::GET, EVENTS, &admin, None).await;
    assert_eq!(empty.status, 200, "{}", empty.text);
    assert_eq!(
        empty.body,
        json!({"items": [], "next_cursor": null, "total": 0})
    );
    let mut entered = Vec::new();
    for kind in ["budget", "policy", "election", "results", "other"] {
        let body = fixture(kind, &format!("fixture's {kind} & annotation"));
        let reply = app
            .call(Method::POST, EVENTS, &admin, Some(body.clone()))
            .await;
        assert_eq!(reply.status, 201, "{}", reply.text);
        for key in ["date", "kind", "description", "source"] {
            assert_eq!(reply.body[key], body[key]);
        }
        assert_eq!(reply.body["entered_by"]["username"], "admin");
        assert_eq!(
            reply.body["entered_ts"],
            app.clock.now().unix_timestamp() * 1000
        );
        let id = reply.body["id"].as_i64().unwrap();
        let row: (String, String, String, String, String, i64) = sqlx::query_as(
            "select e.date::text, e.kind, e.description, e.source, u.username, \
             (extract(epoch from e.entered_at) * 1000)::bigint from market_events e \
             join users u on u.id = e.entered_by where e.id = $1",
        )
        .bind(id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
        assert_eq!(
            row,
            (
                "2026-10-31".into(),
                kind.into(),
                body["description"].as_str().unwrap().into(),
                "scripted fixture".into(),
                "admin".into(),
                app.clock.now().unix_timestamp() * 1000
            )
        );
        let mut duplicate = body;
        duplicate["source"] = json!("a second source does not make a second event");
        let duplicate = app
            .call(Method::POST, EVENTS, &admin, Some(duplicate))
            .await;
        assert_eq!(
            code(&duplicate),
            (409, Some("conflict")),
            "{}",
            duplicate.text
        );
        entered.push((id.to_string(), reply.body));
    }
    assert_eq!(audit(&app, "market_event_entered").await, entered);
    for (id, _) in &entered {
        let path = format!("{EVENTS}/{id}");
        assert_eq!(
            app.call(Method::DELETE, &path, &admin, None).await.status,
            204
        );
        let missing = app.call(Method::DELETE, &path, &admin, None).await;
        assert_eq!(code(&missing), (404, Some("not_found")));
    }
    assert_eq!(audit(&app, "market_event_removed").await, entered);
    let count: i64 = sqlx::query_scalar("select count(*) from market_events")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    app.stop().await;
}

#[tokio::test]
async fn event_payload_errors_name_the_fields_and_never_write_a_row_or_audit() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let bad = json!({"date": "2026-02-30", "kind": "holiday", "description": " ", "source": "\0"});
    let reply = app.call(Method::POST, EVENTS, &admin, Some(bad)).await;
    assert_eq!(
        code(&reply),
        (400, Some("validation_failed")),
        "{}",
        reply.text
    );
    let paths: Vec<_> = reply.body["error"]["details"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["path"].clone())
        .collect();
    assert_eq!(
        paths,
        [
            json!("date"),
            json!("kind"),
            json!("description"),
            json!("source")
        ]
    );
    for field in ["date", "kind", "description", "source"] {
        for value in [Value::Null, json!(1), json!([]), json!({})] {
            let mut body = fixture("other", "test");
            body[field] = value;
            let reply = app.call(Method::POST, EVENTS, &admin, Some(body)).await;
            assert_eq!(code(&reply), (400, Some("bad_request")), "{}", reply.text);
        }
    }
    for body in [
        json!({}),
        json!({"date": "2026-10-31", "kind": "other", "description": "test", "source": "test", "entered_by": "caller"}),
    ] {
        let reply = app.call(Method::POST, EVENTS, &admin, Some(body)).await;
        assert_eq!(code(&reply), (400, Some("bad_request")), "{}", reply.text);
    }
    for id in ["not-an-id", "-1", "0", "999999"] {
        let reply = app
            .call(Method::DELETE, &format!("{EVENTS}/{id}"), &admin, None)
            .await;
        assert_eq!(code(&reply), (404, Some("not_found")));
    }
    assert!(audit(&app, "market_event_entered").await.is_empty());
    assert!(audit(&app, "market_event_removed").await.is_empty());
    let count: i64 = sqlx::query_scalar("select count(*) from market_events")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    app.stop().await;
}

#[tokio::test]
async fn event_paging_is_stable_under_new_entries_and_removal_of_the_cursor_row() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let mut ids = Vec::new();
    for number in 0..6 {
        let reply = app
            .call(
                Method::POST,
                EVENTS,
                &admin,
                Some(fixture("other", &format!("fixture {number}"))),
            )
            .await;
        assert_eq!(reply.status, 201, "{}", reply.text);
        ids.push(reply.body["id"].as_i64().unwrap());
    }
    let first = app
        .call(Method::GET, &format!("{EVENTS}?limit=2"), &admin, None)
        .await;
    assert_eq!(first.status, 200, "{}", first.text);
    let item_ids = |reply: &Reply| -> Vec<i64> {
        reply.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_i64().unwrap())
            .collect()
    };
    assert_eq!(item_ids(&first), [ids[5], ids[4]]);
    assert_eq!(first.body["total"], 6);
    let cursor = first.body["next_cursor"].as_str().unwrap();
    let later = app
        .call(
            Method::POST,
            EVENTS,
            &admin,
            Some(fixture("other", "inserted between pages")),
        )
        .await;
    assert_eq!(later.status, 201, "{}", later.text);
    assert_eq!(
        app.call(
            Method::DELETE,
            &format!("{EVENTS}/{}", ids[4]),
            &admin,
            None
        )
        .await
        .status,
        204
    );
    let second = app
        .call(
            Method::GET,
            &format!("{EVENTS}?limit=2&cursor={cursor}"),
            &admin,
            None,
        )
        .await;
    assert_eq!(item_ids(&second), [ids[3], ids[2]]);
    let cursor = second.body["next_cursor"].as_str().unwrap();
    let last = app
        .call(
            Method::GET,
            &format!("{EVENTS}?limit=2&cursor={cursor}"),
            &admin,
            None,
        )
        .await;
    assert_eq!(item_ids(&last), [ids[1], ids[0]]);
    assert!(last.body["next_cursor"].is_null());
    for query in ["limit=0", "limit=501", "cursor=not-a-cursor"] {
        let reply = app
            .call(Method::GET, &format!("{EVENTS}?{query}"), &admin, None)
            .await;
        assert_eq!(code(&reply), (400, Some("bad_request")), "{}", reply.text);
    }
    app.stop().await;
}

#[tokio::test]
async fn event_entry_and_removal_roll_back_if_the_audit_cannot_be_written() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let first = app
        .call(
            Method::POST,
            EVENTS,
            &admin,
            Some(fixture("other", "kept event")),
        )
        .await;
    assert_eq!(first.status, 201, "{}", first.text);
    sqlx::raw_sql("create function refuse_event_audit() returns trigger language plpgsql as $$ begin \
        if new.action in ('market_event_entered', 'market_event_removed') then raise exception 'test audit failure'; \
        end if; return new; end $$; create trigger refuse_event_audit before insert on audit_events \
        for each row execute function refuse_event_audit()")
        .execute(&app.pool).await.unwrap();
    let failed = app
        .call(
            Method::POST,
            EVENTS,
            &admin,
            Some(fixture("other", "rolled back entry")),
        )
        .await;
    assert_eq!(code(&failed), (500, Some("internal")), "{}", failed.text);
    let failed = app
        .call(
            Method::DELETE,
            &format!("{EVENTS}/{}", first.body["id"]),
            &admin,
            None,
        )
        .await;
    assert_eq!(code(&failed), (500, Some("internal")), "{}", failed.text);
    assert_eq!(failed.body["error"]["message"], "internal error");
    assert!(failed.body["error"]["request_id"].is_string());
    let rows = app.call(Method::GET, EVENTS, &admin, None).await;
    assert_eq!(rows.body["items"], json!([first.body.clone()]));
    assert_eq!(audit(&app, "market_event_entered").await.len(), 1);
    assert!(audit(&app, "market_event_removed").await.is_empty());
    app.stop().await;
}

#[tokio::test]
async fn an_event_names_its_underlying_or_none_for_every_underlying() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let every = app
        .call(
            Method::POST,
            EVENTS,
            &admin,
            Some(fixture("budget", "Union budget")),
        )
        .await;
    assert_eq!(every.status, 201, "{}", every.text);
    assert_eq!(every.body["underlying"], Value::Null);
    let mut tcs = fixture("results", "Q2 results");
    tcs["underlying"] = json!("tcs");
    let entered = app
        .call(Method::POST, EVENTS, &admin, Some(tcs.clone()))
        .await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    assert_eq!(entered.body["underlying"], "TCS");
    let mut infy = tcs.clone();
    infy["underlying"] = json!("INFY");
    let second = app.call(Method::POST, EVENTS, &admin, Some(infy)).await;
    assert_eq!(second.status, 201, "{}", second.text);
    let again = app.call(Method::POST, EVENTS, &admin, Some(tcs)).await;
    assert_eq!(code(&again), (409, Some("conflict")), "{}", again.text);
    let mut bad = fixture("results", "Q2 results");
    bad["underlying"] = json!("NIFTY 50");
    let refused = app.call(Method::POST, EVENTS, &admin, Some(bad)).await;
    assert_eq!(code(&refused), (400, Some("validation_failed")));
    assert_eq!(refused.body["error"]["details"][0]["path"], "underlying");
    let stored: Vec<Option<String>> =
        sqlx::query_scalar("select underlying from market_events order by id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
    assert_eq!(stored, [None, Some("TCS".into()), Some("INFY".into())]);
    let listed = app.call(Method::GET, EVENTS, &admin, None).await;
    let names: Vec<&Value> = listed.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["underlying"])
        .collect();
    assert_eq!(names, [&json!("INFY"), &json!("TCS"), &Value::Null]);
    app.stop().await;
}
