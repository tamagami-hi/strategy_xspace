use super::*;
use crate::what_if::no_weighting::{installed, lacks};

async fn a_live_day(is_weighted: bool) -> Vec<(String, Reply)> {
    let disk = Disk::running(DAY, EXPIRY);
    let file = installed(&disk.world, is_weighted);
    assert_eq!(file.contains("bend"), is_weighted);
    let morning = Morning::over(disk, LATE, &format!("{ENTERED}{HOLIDAY}")).await;
    let day = morning.once_held(LATE).await;
    assert_eq!(day["refused"], Value::Null);
    let id = morning.open(&morning.ann).await["replay_id"].clone();
    let on = (&morning.ann, id.as_str().unwrap());
    let set = morning.on(Method::PUT, on, "/what-if", json!({})).await;
    let mut answers = vec![("start".to_string(), set)];
    morning.go_on(LATE, LATE + 1).await;
    morning.drawn_at(on, LATE + 1).await;
    let ts = (ends(LATE as u64 + 1) + 300) * 1_000;
    let asked = [
        "/what-if/picture?of=spot,atm_straddle,atm_iv,futures_gap".to_string(),
        format!("/what-if/chain?line=normal&ts={ts}&spread=3"),
        format!("/what-if/reading?line=lower&ts={ts}&contract=atm_straddle"),
    ];
    for path in asked {
        let read = morning.on(Method::GET, on, &path, Value::Null).await;
        answers.push((path, read));
    }
    morning.app.stop().await;
    answers
}

#[tokio::test(flavor = "multi_thread")]
async fn a_live_day_needs_no_weighting_in_the_rule_either() {
    let (bare, weighted) = (a_live_day(false).await, a_live_day(true).await);
    let mut found = Vec::new();
    for ((asked, one), (_, two)) in bare.iter().zip(&weighted) {
        assert_eq!(
            (one.status, two.status),
            (200, 200),
            "{asked}: {}",
            one.text
        );
        lacks(&one.body, &two.body, asked, &mut found);
    }
    assert_eq!(found, Vec::<String>::new());
}
