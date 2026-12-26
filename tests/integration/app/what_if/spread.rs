use super::reading::{at_the, started};
use super::*;
use crate::whatif_world::SPREAD_SHARE;

const LATER: usize = 10;
const SIDES: [&str; 2] = ["ce", "pe"];

fn paise(value: &Value) -> i64 {
    value.as_i64().unwrap()
}

fn in_steps(paise: f64) -> i64 {
    ((paise / 5.0).round() as i64 * 5).max(5)
}

#[tokio::test]
async fn the_price_stays_the_middle_and_the_whole_spread_stands_beside_it_with_its_days() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let of = |times: u8| format!("chain?line=normal&ts={}&spread={times}", at_the(LATER));
    let mut chains = Vec::new();
    for times in [0, 1, 3, 10] {
        let chain = held.read(&id, &of(times)).await;
        assert_eq!(chain.status, 200, "{}", chain.text);
        assert_eq!(chain.body["spread_added"], Value::Null);
        let rows = chain.body["strikes"].as_array().unwrap().clone();
        chains.push((f64::from(times), rows));
    }
    let (_, without) = chains.remove(0);
    let (mut measured, mut not_measured) = (0, 0);
    for (times, rows) in &chains {
        assert_eq!(rows.len(), without.len());
        for (row, middle) in rows.iter().zip(&without) {
            for side in SIDES {
                let (price, middle) = (&row[side], &middle[side]);
                assert_eq!(price["price_paise"], middle["price_paise"]);
                let nothing = [&middle["spread_paise"], &middle["spread_days"]];
                assert_eq!(nothing, [&Value::Null; 2]);
                assert_eq!(middle["missing"]["spread_paise"], Value::Null);
                if price["spread_paise"].is_null() {
                    let missing = &price["missing"]["spread_paise"];
                    assert_eq!(missing, "no_day_measured", "{row}");
                    assert_eq!(price["spread_days"], Value::Null);
                    not_measured += 1;
                    continue;
                }
                let share = SPREAD_SHARE * paise(&price["price_paise"]) as f64;
                let whole = share.max(5.0) * times;
                let off = paise(&price["spread_paise"]) - in_steps(whole);
                assert!(off.abs() <= 5, "{times}: {row}");
                assert!((3..=5).contains(&paise(&price["spread_days"])), "{row}");
                measured += 1;
            }
        }
    }
    assert!(
        measured > 10 && not_measured > 10,
        "{measured} {not_measured}"
    );
}

#[tokio::test]
async fn the_real_day_s_prices_are_trades_and_another_spread_is_refused() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let real = format!("chain?line=real&ts={}&spread=1", at_the(0));
    let real = held.read(&id, &real).await;
    assert_eq!(real.status, 200, "{}", real.text);
    let row = &real.body["strikes"][0]["ce"];
    assert_eq!(row["missing"]["spread_paise"], "a_traded_price", "{row}");
    for times in ["2", "-1", "wide"] {
        let asked = format!("chain?line=normal&ts={}&spread={times}", at_the(LATER));
        assert_eq!(held.read(&id, &asked).await.status, 400, "{times}");
    }
}
