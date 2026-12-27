use super::reading::started;
use super::*;

const ITS_MINUTE: u64 = 355;

#[tokio::test]
async fn a_decision_outside_the_schedule_is_told_from_its_own_minute_on() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let told = |set: Reply| {
        assert_eq!(set.status, 200, "{}", set.text);
        let events = set.body["events"].as_array().unwrap().iter();
        let kinds = events.map(|event| event["kind"].as_str().unwrap().to_string());
        let kinds = kinds.collect::<Vec<String>>().join(",");
        (kinds, set.body["warnings"].clone())
    };
    held.go_to(&id, ends(ITS_MINUTE - 1)).await;
    let (kinds, warnings) = told(held.put(&id, json!({"seed": 1})).await);
    assert_eq!(kinds, "budget");
    assert_eq!(warnings, json!(["not_judged_yet", "budget_day"]));
    let explained = held.picture(&id, "spot").await.body["explained"].clone();
    assert_eq!(explained.as_array().unwrap().len(), 1, "{explained}");
    held.go_to(&id, ends(ITS_MINUTE)).await;
    let (kinds, warnings) = told(held.put(&id, json!({"seed": 1})).await);
    assert_eq!(kinds, "budget,policy");
    assert_eq!(warnings, json!(["not_judged_yet", "budget_day", "rbi_day"]));
}
