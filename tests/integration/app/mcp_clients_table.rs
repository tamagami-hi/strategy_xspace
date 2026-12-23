use crate::db::TestDatabase;
use sqlx::PgPool;
use uuid::Uuid;

async fn user(pool: &PgPool, name: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into users (id, username, role, password_hash, must_change_password, active, \
         created_at) values ($1, $2, 'user', 'x', false, true, now())",
    )
    .bind(id)
    .bind(name)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn add(pool: &PgPool, owner: Uuid, name: &str, client_id: &str) -> Result<Uuid, String> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into mcp_clients (id, name, user_id, client_id, created_by, created_at) \
         values ($1, $2, $3, $4, $3, now())",
    )
    .bind(id)
    .bind(name)
    .bind(owner)
    .bind(client_id)
    .execute(pool)
    .await
    .map(|_| id)
    .map_err(|error| error.to_string())
}

async fn revoke(pool: &PgPool, id: Uuid, by: Uuid) {
    sqlx::query("update mcp_clients set revoked_at = now(), revoked_by = $2 where id = $1")
        .bind(id)
        .bind(by)
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_live_client_id_or_name_is_held_by_one_row_until_it_is_revoked() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "reader").await;
    let first = add(&pool, owner, "Laptop", "abc.access").await.unwrap();
    let same_id = add(&pool, owner, "Desk", "abc.access").await;
    assert!(same_id.unwrap_err().contains("mcp_clients_client_id"));
    let same_name = add(&pool, owner, "LAPTOP", "def.access").await;
    assert!(same_name.unwrap_err().contains("mcp_clients_name"));
    revoke(&pool, first, owner).await;
    add(&pool, owner, "Laptop", "abc.access").await.unwrap();
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_name_and_a_client_id_keep_to_their_lengths() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "reader").await;
    assert!(add(&pool, owner, "", "a").await.is_err());
    assert!(add(&pool, owner, &"n".repeat(61), "b").await.is_err());
    assert!(add(&pool, owner, "ok", "").await.is_err());
    assert!(add(&pool, owner, "ok", &"c".repeat(201)).await.is_err());
    add(&pool, owner, &"n".repeat(60), &"c".repeat(200))
        .await
        .unwrap();
    database.drop(Some(pool)).await;
}
