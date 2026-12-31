use super::*;
use crate::whatif_shares::DRAWN_BY;
use crate::whatif_world::rule;
use ssp_core::whatif::answered::Method as Drawn;
use ssp_core::whatif::behind::Form;
use ssp_core::whatif::notes::NOTES_FILE;

const OFFER: &str = "/api/v1/what-if/offer?underlying=";

async fn offered(held: &Held, underlying: &str) -> Value {
    let path = format!("{OFFER}{underlying}");
    let answered = held.app.call(Method::GET, &path, &held.ann, None).await;
    assert_eq!(answered.status, 200, "{}", answered.text);
    answered.body
}

#[tokio::test]
async fn the_offer_names_the_rule_the_days_and_what_is_not_judged_yet() {
    let world = World::new();
    let held = Held::of(&world).await;
    let offer = offered(&held, "NIFTY").await;
    let day = DAY.to_string();
    let told = [
        ("underlying", json!("NIFTY")),
        ("first_day", json!(day)),
        ("days", json!({"minutes": [day], "seconds": [day]})),
        ("refused", json!([])),
        ("expiry_days", json!([])),
        (
            "starts",
            json!({"first": "09:20", "every_minutes": 1, "last": "15:29"}),
        ),
        (
            "named_days",
            json!([
                {"day": day, "words": "a made-up budget"},
                {"day": day, "words": UNPLANNED},
            ]),
        ),
        ("events_entered", json!({"2026": true})),
        ("spreads", json!({"days": {"fast_fall": 2, "fast_rise": 3}})),
        ("notes", json!([])),
        (
            "watch",
            json!({
                "since": "2026-09-01",
                "days": 0,
                "closed_outside": 0,
                "starts": {},
                "straddle_band": {"last_days": 20, "after_each_day": []},
                "reason": "not_opened_yet",
            }),
        ),
    ];
    for (name, wanted) in told {
        assert_eq!(offer[name], wanted, "{name}");
    }
    let rule = &offer["rule"];
    assert_eq!(
        (&rule["form"], &rule["bends"]),
        (&json!("b_one"), &json!(false))
    );
    assert_eq!(rule["years"], json!([2025, 2026]));
    let marks = offer["marks"].as_object().unwrap();
    let judged = marks.iter().filter(|(name, _)| *name != "time_alone");
    assert!(judged.clone().count() == 4 && judged.clone().all(|(_, mark)| mark.is_null()));
    let lots = offer["lot_sizes"].as_array().unwrap();
    assert!(
        lots.contains(&json!({"from": "2026-01-06", "units": 65})),
        "{lots:?}"
    );
    assert_eq!(offer["missing"]["vix_groups"], "not_judged_yet");
    let mut found = Vec::new();
    unbuilt(&offer, "offer", &mut found);
    assert_eq!(found, Vec::<String>::new());
    assert_eq!(offer["missing"]["spreads"], Value::Null);
}

#[tokio::test]
async fn a_day_before_the_rule_is_named_with_its_reason_and_its_start_is_refused() {
    let world = World::new();
    rule(&[2027]).write(&world.rule()).unwrap();
    let held = Held::of(&world).await;
    let offer = offered(&held, "NIFTY").await;
    let day = DAY.to_string();
    let refused = json!([{"day": day, "reason": "before_the_rule"}]);
    assert_eq!(offer["refused"], refused);
    assert_eq!(offer["days"], json!({"minutes": [], "seconds": []}));
    assert_eq!(offer["named_days"][0]["reason"], "before_the_rule");
    let id = held.opened(Some("candles"), LATE).await;
    let start = refused_for(&held.put(&id, json!({"seed": 1})).await);
    assert_eq!((start.0, start.2.as_str()), (422, "before_the_rule"));
}

#[tokio::test]
async fn an_underlying_without_a_rule_is_offered_no_day() {
    let world = World::new();
    let held = Held::of(&world).await;
    let offer = offered(&held, "SENSEX").await;
    assert_eq!(offer["rule"], Value::Null);
    assert_eq!(offer["days"], json!({"minutes": [], "seconds": []}));
    assert_eq!(offer["first_day"], Value::Null);
    assert_eq!(offer["missing"]["rule"], "no_rule");
    let path = OFFER.trim_end_matches("?underlying=");
    let unnamed = held.app.call(Method::GET, path, &held.ann, None).await;
    assert_eq!(unnamed.status, 400);
}

#[tokio::test]
async fn a_past_that_lacks_a_year_draws_nothing_and_is_named() {
    let world = World::new();
    let years = std::fs::read_dir(world.table()).unwrap();
    let years = years.map(|year| year.unwrap().path());
    let mut years: Vec<_> = years
        .filter(|year| year.extension().is_some_and(|kind| kind == "parquet"))
        .collect();
    years.sort();
    assert!(years.len() > 1, "{years:?}");
    std::fs::remove_file(&years[0]).unwrap();
    let held = Held::of(&world).await;
    let offer = offered(&held, "NIFTY").await;
    assert_eq!(
        (&offer["rule"], &offer["first_day"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(offer["missing"]["rule"], "no_past");
    let id = held.opened(Some("candles"), LATE).await;
    let start = refused_for(&held.put(&id, json!({"seed": 1})).await);
    assert_eq!((start.0, start.2.as_str()), (422, "no_past"));
}

#[tokio::test]
async fn a_day_that_comes_after_the_app_s_start_is_offered_without_another_start() {
    let world = World::new();
    let candles = world.candles();
    let mut folders = vec![candles.clone()];
    let mut of_the_day = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            match path.is_dir() {
                true => folders.push(path),
                false if name.contains(&DAY.to_string()) => of_the_day.push(path),
                false => {}
            }
        }
    }
    let kept = tempfile::tempdir().unwrap();
    let away = |at: usize| kept.path().join(at.to_string());
    assert!(of_the_day.len() > 2, "{of_the_day:?}");
    for (at, path) in of_the_day.iter().enumerate() {
        std::fs::copy(path, away(at)).unwrap();
        std::fs::remove_file(path).unwrap();
    }
    let held = Held::of(&world).await;
    let before = offered(&held, "NIFTY").await;
    assert_eq!(before["days"]["minutes"], json!([]));
    for (at, path) in of_the_day.iter().enumerate() {
        std::fs::copy(away(at), path).unwrap();
    }
    let after = offered(&held, "NIFTY").await;
    assert_eq!(after["days"]["minutes"], json!([DAY.to_string()]));
    let no_rate = "delete from risk_free_rates";
    sqlx::query(no_rate).execute(&held.app.pool).await.unwrap();
    let without = offered(&held, "NIFTY").await;
    let refused = json!([{"day": DAY.to_string(), "reason": "unread"}]);
    assert_eq!(without["refused"], refused);
}

#[tokio::test]
async fn a_start_before_the_first_one_offered_is_too_early_and_says_from_when() {
    let world = World::new();
    let held = Held::of(&world).await;
    let first = offered(&held, "NIFTY").await["starts"]["first"].clone();
    let id = held.opened(Some("candles"), 4).await;
    let start = held.put(&id, json!({"seed": 417})).await;
    let wanted = (422, "what_if_refused".into(), "too_early".into());
    assert_eq!(refused_for(&start), wanted);
    assert!(
        start.text.contains(first.as_str().unwrap()),
        "{}",
        start.text
    );
    held.go_to(&id, ends(5)).await;
    let start = held.put(&id, json!({"seed": 417})).await;
    assert_eq!(start.status, 200, "{}", start.text);
}

#[tokio::test]
async fn the_notes_beside_the_rule_are_told_and_those_on_another_form_are_not() {
    let notes = json!([
        {"about": "far_options", "days_left": [0, 1], "words": "a made-up sentence"},
        {"about": "paths", "days_left": null, "words": "another"},
    ]);
    for (form, told) in [(DRAWN_BY, notes.clone()), (Form::plain(60), json!([]))] {
        let world = World::new();
        let method = Drawn::of(&rule(&[2025, 2026]), form);
        let laid = json!({"underlying": "NIFTY", "method": method, "notes": notes});
        std::fs::write(world.folder().join(NOTES_FILE), laid.to_string()).unwrap();
        let held = Held::of(&world).await;
        assert_eq!(offered(&held, "NIFTY").await["notes"], told);
        assert_eq!(offered(&held, "BANKNIFTY").await["notes"], json!([]));
    }
}
