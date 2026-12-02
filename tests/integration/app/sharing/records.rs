use super::support::{admin_stop, copy_id, count, give, share, stop};
use crate::isolation::world;
use serde_json::Value;
use uuid::Uuid;

type Event = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
);

async fn events(app: &crate::app::TestApp) -> Vec<Event> {
    sqlx::query_as(
        "select actor_username, action, target_kind, target_id, detail->>'owner', \
         detail->>'receiver' from audit_events \
         where action in ('run_shared', 'strategy_copied', 'share_stopped') order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

fn event(actor: &str, action: &str, kind: &str, id: Uuid, receiver: &str) -> Event {
    (
        actor.to_string(),
        action.to_string(),
        kind.to_string(),
        id.to_string(),
        Some("alice".to_string()),
        Some(receiver.to_string()),
    )
}

#[tokio::test]
async fn every_share_copy_and_stop_is_in_the_audit_log_naming_both_users() {
    let world = world().await;
    let app = &world.app;
    assert_eq!(
        share(app, &world.alice.0, world.run, "grace").await.status,
        200
    );
    let copy = copy_id(&give(app, &world.alice.0, world.strategy, "bob").await);
    assert_eq!(
        stop(app, &world.alice.0, world.run, world.grace.1.id)
            .await
            .status,
        204
    );
    assert_eq!(
        share(app, &world.alice.0, world.run, "bob").await.status,
        201
    );
    let stopped = admin_stop(app, &world.admin.0, world.run, world.bob.1.id).await;
    assert_eq!(stopped.status, 204, "{}", stopped.text);
    let (run, strategy) = (world.run, world.strategy);
    assert_eq!(
        events(app).await,
        [
            event("alice", "run_shared", "run", run, "grace"),
            event("alice", "strategy_copied", "strategy", strategy, "bob"),
            event("alice", "share_stopped", "run", run, "grace"),
            event("alice", "run_shared", "run", run, "bob"),
            event("admin", "share_stopped", "run", run, "bob"),
        ]
    );
    let detail: Value =
        sqlx::query_scalar("select detail from audit_events where action = 'strategy_copied'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(detail["copy_id"], copy.to_string());
    assert_eq!(detail["version"], 1);
    world.app.stop().await;
}

const HELD: &str = "select (select count(*) from shares) * 1000000 \
     + (select count(*) from strategies) * 10000 \
     + (select count(*) from notifications) * 100 \
     + (select count(*) from audit_events where action <> 'admin_opened')";

#[tokio::test]
async fn a_notice_that_fails_leaves_no_share_copy_stop_or_audit_row() {
    let world = world().await;
    let app = &world.app;
    let before = count(app, HELD).await;
    sqlx::raw_sql(
        "create function refuse_notice() returns trigger language plpgsql as $$ begin \
         raise exception 'deliberate notice failure'; end $$; create trigger refuse_notice \
         before insert on notifications for each row execute function refuse_notice()",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let grace = world.grace.1.id;
    let replies = [
        share(app, &world.alice.0, world.run, "bob").await,
        give(app, &world.alice.0, world.strategy, "bob").await,
        stop(app, &world.alice.0, world.run, grace).await,
        admin_stop(app, &world.admin.0, world.run, grace).await,
    ];
    for reply in replies {
        assert_eq!(reply.status, 500, "{}", reply.text);
        assert!(!reply.text.contains("deliberate notice failure"));
    }
    assert_eq!(count(app, HELD).await, before);
    sqlx::raw_sql("drop trigger refuse_notice on notifications; drop function refuse_notice()")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        share(app, &world.alice.0, world.run, "bob").await.status,
        201
    );
    assert_eq!(count(app, HELD).await, before + 1_000_000 + 100 + 1);
    world.app.stop().await;
}
