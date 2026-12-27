use super::reading::at_the;
use super::*;
use crate::whatif_world::rule;
use ssp_core::whatif::form::Shape;
use ssp_core::whatif::growth::{Growth, PLACES};

const EARLY: u64 = 320;
const TEN_CLOSEST: usize = 10;
const SAYS_THERE_IS_NONE: &str = "\"bends\":false,";
const NAMES_IT: [&str; 4] = ["bend", "bent", "weight", "distance"];

pub(crate) fn installed(world: &World, is_weighted: bool) -> String {
    let mut made = rule(&[2025, 2026]);
    made.form.shape = Shape::Slope;
    if is_weighted {
        made.bends_sha256 = Some("be".repeat(32));
        let growth = |place: f64| 0.2 + 0.4 * place.abs().min(1.0);
        let bend = Growth {
            level: PLACES.map(growth),
            gain: PLACES.map(|place| 0.1 * place.abs().min(1.0)),
        };
        let years = made.years.iter_mut();
        let dials = years.flat_map(|year| year.dials.iter_mut());
        dials.for_each(|dial| dial.bend = Some(bend));
    }
    made.write(&world.rule()).unwrap();
    std::fs::read_to_string(world.rule()).unwrap()
}

fn is_a_reason(at: &str) -> bool {
    ["missing", "refused", "warnings"]
        .iter()
        .any(|name| at.contains(name))
}

pub(crate) fn lacks(bare: &Value, weighted: &Value, at: &str, found: &mut Vec<String>) {
    match (bare, weighted) {
        (Value::Object(bare), Value::Object(weighted)) => {
            for (name, value) in weighted {
                let place = format!("{at}/{name}");
                match bare.get(name) {
                    Some(held) => lacks(held, value, &place, found),
                    None if is_a_reason(at) => {}
                    None => found.push(format!("{place} is not there")),
                }
            }
            let more = bare.keys().filter(|name| !weighted.contains_key(*name));
            found.extend(more.map(|name| format!("{at}/{name} is there only without")));
        }
        (Value::Array(bare), Value::Array(weighted)) => {
            if bare.is_empty() != weighted.is_empty() {
                found.push(format!("{at} holds {} for {}", bare.len(), weighted.len()));
            }
            let both = bare.iter().zip(weighted).enumerate();
            both.for_each(|(place, (one, two))| lacks(one, two, &format!("{at}/{place}"), found));
        }
        (Value::Null, other) if !other.is_null() => found.push(format!("{at} is null")),
        (other, Value::Null) if !other.is_null() && is_a_reason(at) => {
            found.push(format!("{at} is {other}"));
        }
        _ => {}
    }
}

async fn every_answer(world: &World) -> Vec<(String, Reply)> {
    let held = Held::of(world).await;
    let offer = "/api/v1/what-if/offer?underlying=NIFTY";
    let offer = held.app.call(Method::GET, offer, &held.ann, None).await;
    let mut answers = vec![("offer".to_string(), offer)];
    let id = held.opened(Some("candles"), EARLY).await;
    let put = held.put(&id, json!({"seed": 417})).await;
    answers.push(("start".to_string(), put));
    held.go_to(&id, ends(LATE)).await;
    held.drawn_at(&id, LATE).await;
    let line = json!({"seed": 417, "line": {"kind": "move", "percent": 0.4}});
    for of in [
        "spot,atm_straddle,atm_iv,futures_gap",
        "ce",
        "pe",
        "straddle",
    ] {
        let of = match of.contains(',') {
            true => of.to_string(),
            false => format!("{of}:{OPENS_AT}"),
        };
        answers.push((of.clone(), held.picture(&id, &of).await));
    }
    answers.push(("a line".to_string(), held.put(&id, line).await));
    answers.push(("its picture".to_string(), held.picture(&id, "spot").await));
    let (now, later) = (at_the(0), at_the(10));
    let mut asked = vec![format!("chain?line=real&ts={now}&spread=1")];
    for line in ["lower", "normal", "upper", "added"] {
        asked.push(format!("chain?line={line}&ts={later}&spread=3"));
        for contract in ["atm_straddle", "ce", "pe"] {
            let contract = match contract {
                "atm_straddle" => contract.to_string(),
                side => format!("{side}:{OPENS_AT}"),
            };
            asked.push(format!(
                "reading?line={line}&ts={later}&contract={contract}"
            ));
        }
    }
    for asked in asked {
        let read = held.read(&id, &asked).await;
        answers.push((asked, read));
    }
    answers
}

#[tokio::test]
async fn a_rule_without_a_weighting_answers_all_that_one_with_it_answers() {
    let world = World::new();
    let file = installed(&world, false);
    assert!(!file.contains("bend"), "the rule holds no weighting at all");
    let bare = every_answer(&world).await;
    assert!(installed(&world, true).contains("bends_sha256"));
    let weighted = every_answer(&world).await;
    let mut found = Vec::new();
    let mut parted = 0;
    for ((asked, one), (_, two)) in bare.iter().zip(&weighted) {
        assert_eq!(
            (one.status, two.status),
            (200, 200),
            "{asked}: {}",
            one.text
        );
        lacks(&one.body, &two.body, asked, &mut found);
        let told = one.text.to_lowercase().replace(SAYS_THERE_IS_NONE, "");
        let named = NAMES_IT.iter().find(|word| told.contains(*word));
        assert_eq!(named, None, "{asked}: {}", one.text);
        parted += usize::from(one.text != two.text);
    }
    assert_eq!(found, Vec::<String>::new());
    assert!(parted > 10, "the weighting changed only {parted} answers");
    assert_eq!(bare[0].1.body["rule"]["bends"], false);
    assert_eq!(weighted[0].1.body["rule"]["bends"], true);
    let of = |name: &str| {
        let answer = bare.iter().find(|(asked, _)| asked.starts_with(name));
        &answer.unwrap().1.body
    };
    let ranked = &of("spot,")["ranked"]["closest"];
    assert_eq!(ranked.as_array().unwrap().len(), TEN_CLOSEST);
    let reading = of("reading?line=normal");
    for part in ["why", "greeks", "time", "peak"] {
        assert!(reading[part].is_object(), "{part}: {}", reading[part]);
    }
    assert!(of("a line")["line"].is_object());
}
