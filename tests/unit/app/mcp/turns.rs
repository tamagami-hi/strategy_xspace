use super::*;

#[tokio::test]
async fn a_third_call_for_one_connection_waits_and_gives_up_after_its_wait() {
    let turns = Turns::waiting(Duration::from_millis(20));
    let client = Uuid::now_v7();
    let first = turns.take(client).await.unwrap();
    let _second = turns.take(client).await.unwrap();
    assert!(turns.take(client).await.is_none());
    drop(first);
    assert!(turns.take(client).await.is_some());
}

#[tokio::test]
async fn all_connections_share_two_places_so_a_third_call_of_any_of_them_waits() {
    let turns = Turns::waiting(Duration::from_millis(20));
    let first = turns.take(Uuid::now_v7()).await.unwrap();
    let _second = turns.take(Uuid::now_v7()).await.unwrap();
    assert!(turns.take(Uuid::now_v7()).await.is_none());
    drop(first);
    assert!(turns.take(Uuid::now_v7()).await.is_some());
}

#[test]
fn the_wait_is_thirty_seconds_and_said_in_whole_seconds() {
    assert_eq!(Turns::default().wait_seconds(), 30);
    assert_eq!(Turns::waiting(Duration::from_millis(20)).wait_seconds(), 1);
}
