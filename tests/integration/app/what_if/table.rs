use super::*;
use crate::whatif_world::rule;
use ssp_core::whatif::form::{After, Dial, Shape};
use ssp_core::whatif::lock::sha256_hex;

const EARLY: u64 = 290;
const EACH_SIDE: usize = 4;
const CONTRACTS: [&str; 3] = ["straddle", "pe", "ce"];

async fn started(world: &World) -> (Held, String) {
    let held = Held::of(world).await;
    let id = held.opened(Some("candles"), EARLY).await;
    let set = held.put(&id, json!({"seed": 417})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    (held, id)
}

impl Held {
    async fn table(&self, id: &str, asked: &str) -> Value {
        let read = self.read(id, &format!("table?{asked}")).await;
        assert_eq!(read.status, 200, "{asked}: {}", read.text);
        read.body
    }
}

fn answers_more_the_longer_it_takes(world: &World) {
    let mut made = rule(&[2025, 2026]);
    made.form.shape = Shape::Slope;
    let years = made.years.iter_mut();
    for dial in years.flat_map(|year| year.dials.iter_mut()) {
        let dials = match dial.key.after {
            After::One | After::Five => 0.1,
            After::Fifteen => 0.4,
            After::Sixty | After::Long | After::Close => 0.8,
        };
        dial.dial = Dial::One { dial: dials };
    }
    made.write(&world.rule()).unwrap();
}

fn number(value: &Value) -> i64 {
    value
        .as_i64()
        .unwrap_or_else(|| panic!("no number: {value}"))
}

fn row(table: &Value, minutes: u64) -> &Value {
    let mut rows = table["rows"].as_array().unwrap().iter();
    rows.find(|row| row["minutes"] == json!(minutes)).unwrap()
}

fn mark(asked: &str, way: &str, passed: bool) -> Value {
    json!({"asked": asked, "way": way, "days_left": 2, "minutes": 60, "passed": passed})
}

#[tokio::test]
async fn the_table_says_what_an_option_is_worth_by_time_and_level_and_no_level_that_nobody_judged()
{
    let world = World::new();
    let (held, id) = started(&world).await;
    let now = ends(EARLY) * 1_000;
    for side in CONTRACTS {
        let contract = format!("{side}:{OPENS_AT}");
        let table = held
            .table(&id, &format!("contract={contract}&version=1"))
            .await;
        assert_eq!(
            (&table["contract"], &table["missing"]),
            (&json!(contract), &Value::Null)
        );
        assert_eq!(
            (&table["strike_paise"], &table["lot_units"]),
            (&json!(OPENS_AT), &json!(65))
        );
        assert_eq!(
            (&table["minute_ts"], &table["now"]["ts"]),
            (&json!(now), &json!(now))
        );
        assert_eq!(table["now"]["price_is"], "traded");
        let levels: Vec<i64> = table["levels_paise"]
            .as_array()
            .unwrap()
            .iter()
            .map(number)
            .collect();
        assert!(levels.windows(2).all(|two| two[1] - two[0] == 10_000));
        let index = number(&table["now"]["index_paise"]);
        assert_eq!((levels.len(), &table["nearest"]), (9, &json!(EACH_SIDE)));
        assert!((levels[EACH_SIDE] - index).abs() <= 5_000);
        let rows = table["rows"].as_array().unwrap();
        let minutes: Vec<&Value> = rows.iter().map(|row| &row["minutes"]).collect();
        let wanted = [json!(0), json!(15), json!(30), json!(60), Value::Null];
        assert_eq!(minutes, wanted.iter().collect::<Vec<_>>());
        let price = number(&table["now"]["price_paise"]);
        assert_eq!(table["now"]["last_trade_paise"], json!(price));
        for row in rows {
            for at in 0..levels.len() {
                let part = |name: &str| number(&row[name][at]);
                let parts = ["index_paise", "time_paise", "volatility_paise"].map(part);
                assert_eq!(price + parts.iter().sum::<i64>(), part("paise"), "{row}");
            }
            let needs = row["needs"].as_array().unwrap();
            assert_eq!(needs.len(), if side == "straddle" { 2 } else { 1 });
            for level in needs {
                let told = (&level["paise"], &level["missing"]);
                assert_eq!(told, (&Value::Null, &json!("level_not_judged_yet")));
            }
        }
        let last = rows.last().unwrap();
        assert_eq!(
            (&last["is_settlement"], &last["iv"]),
            (&json!(true), &Value::Null)
        );
        let highest = &table["highest"];
        assert_eq!(table["wanted_paise"], highest["paise"]);
        assert!(highest["ts"].as_u64().unwrap() > ends(15) * 1_000);
    }
    let spot = held.picture(&id, "spot").await.body["charts"][0]["lines"][1]["values"][0].clone();
    let table = held.table(&id, "contract=atm_straddle&step=20000").await;
    let off = number(&table["now"]["index_paise"]) - number(&spot);
    assert!(
        off.abs() <= 1,
        "the picture rounds in single precision: {off}"
    );
    let levels = &table["levels_paise"];
    assert_eq!(number(&levels[1]) - number(&levels[0]), 20_000);
}

#[tokio::test]
async fn what_is_typed_takes_the_place_of_the_market_and_the_rest_goes_on_following_it() {
    let world = World::new();
    answers_more_the_longer_it_takes(&world);
    let (held, id) = started(&world).await;
    let of = format!("contract=straddle:{OPENS_AT}");
    let market = held.table(&id, &of).await;
    let (worth, index) = (
        number(&market["now"]["price_paise"]),
        number(&market["now"]["index_paise"]),
    );
    let dearer = held
        .table(&id, &format!("{of}&price={}&wanted=90000", worth + 5_000))
        .await;
    assert_eq!(
        (&dearer["now"]["price_is"], &dearer["now"]["price_paise"]),
        (&json!("typed"), &json!(worth + 5_000))
    );
    assert_eq!(
        (&dearer["wanted_paise"], &dearer["highest"]),
        (&json!(90_000), &market["highest"])
    );
    assert_eq!(dearer["now"]["index_paise"], json!(index));
    let iv = |table: &Value| table["now"]["iv"].as_f64().unwrap();
    assert!(iv(&dearer) > iv(&market));
    let there = |table: &Value| number(&row(table, 30)["paise"][EACH_SIDE]);
    assert!(there(&dearer) > there(&market));
    let nearest = held.table(&id, "contract=atm_straddle").await;
    let ago = number(&nearest["now"]["ts"]) - number(&nearest["highest"]["ts"]);
    assert!(ago > 60 * 60 * 1_000, "seen long before a quarter ago");
    let wanted = number(&nearest["wanted_paise"]);
    let now = |table: &Value| row(table, 0)["paise"].clone();
    for typed in [wanted, wanted + 5_000] {
        let typed = format!("contract=atm_straddle&wanted={typed}");
        let typed = held.table(&id, &typed).await;
        assert_eq!(
            now(&typed),
            now(&nearest),
            "a price that somebody looks for changes no price of now"
        );
    }

    let level = number(&market["levels_paise"][EACH_SIDE + 1]);
    let at = (ends(EARLY) + 15 * 60) * 1_000;
    let elsewhere = held
        .table(&id, &format!("{of}&index={level}&at={at}"))
        .await;
    assert_eq!(
        (&elsewhere["now"]["ts"], &elsewhere["now"]["index_paise"]),
        (&json!(at), &json!(level))
    );
    assert_eq!(elsewhere["now"]["price_is"], "by_the_rule");
    let cell = number(&row(&market, 15)["paise"][EACH_SIDE + 1]);
    assert_eq!(elsewhere["now"]["price_paise"], json!(cell));

    let far = index + index / 20;
    let refused = held.table(&id, &format!("{of}&index={far}")).await;
    assert_eq!(
        (&refused["rows"], &refused["missing"]),
        (&Value::Null, &json!("out_of_reach"))
    );
    let price = (far - OPENS_AT + 10_000) / 5 * 5;
    let priced = held
        .table(&id, &format!("{of}&index={far}&price={price}"))
        .await;
    assert_eq!(
        (&priced["missing"], &priced["now"]["price_paise"]),
        (&Value::Null, &json!(price))
    );
    let cheap = held
        .table(&id, &format!("{of}&index={far}&price=100"))
        .await;
    assert_eq!(cheap["missing"], "less_than_it_pays_at_once");
}

#[tokio::test]
async fn volatility_stands_down_the_side_or_goes_to_a_level_of_ones_own() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let of = format!("contract=straddle:{OPENS_AT}");
    let market = held.table(&id, &of).await;
    let side = held
        .table(&id, &format!("{of}&side=volatility&later=30"))
        .await;
    let rows = side["rows"].as_array().unwrap();
    let times: Vec<f64> = rows
        .iter()
        .map(|row| row["times"].as_f64().unwrap())
        .collect();
    assert_eq!(times, [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0]);
    assert!(rows.iter().all(|row| row["minutes"] == json!(30)));
    assert_eq!(rows[2]["paise"], row(&market, 30)["paise"]);
    let own = held
        .table(&id, &format!("{of}&volatility=0.4&within=30"))
        .await;
    assert_eq!(
        [&row(&own, 30)["iv"], &row(&own, 60)["iv"]],
        [&json!(0.4), &json!(0.4)]
    );
    assert_eq!(row(&own, 0)["iv"], market["now"]["iv"]);
    let late = held
        .table(&id, &format!("{of}&side=volatility&later=120"))
        .await;
    assert_eq!(
        (&late["rows"], &late["missing"]),
        (&Value::Null, &json!("too_late"))
    );
}

#[tokio::test]
async fn an_ask_that_means_nothing_is_refused_and_an_old_picture_is_named() {
    let world = World::new();
    let (held, id) = started(&world).await;
    let half = ends(EARLY) * 1_000 + 500;
    for wrong in [
        "contract=straddle:1".to_string(),
        "contract=both:1410000".to_string(),
        "contract=atm_straddle&step=2500".to_string(),
        "contract=atm_straddle&price=4".to_string(),
        "contract=atm_straddle&wanted=-5".to_string(),
        "contract=atm_straddle&index=100".to_string(),
        format!("contract=atm_straddle&at={half}"),
        format!("contract=atm_straddle&at={}", ends(500) * 1_000),
        format!("contract=atm_straddle&at={}", ends(0) * 1_000),
        "contract=atm_straddle&later=30".to_string(),
        "contract=atm_straddle&side=volatility&later=45".to_string(),
        "contract=atm_straddle&side=length".to_string(),
        "contract=atm_straddle&volatility=0.2".to_string(),
        "contract=atm_straddle&volatility=0.2&within=20".to_string(),
        "contract=atm_straddle&volatility=NaN&within=30".to_string(),
        "contract=atm_straddle&side=volatility&volatility=0.2&within=30".to_string(),
    ] {
        let asked = held.read(&id, &format!("table?{wrong}")).await;
        assert_eq!(asked.status, 400, "{wrong}: {}", asked.text);
    }
    let old = held
        .read(&id, "table?contract=atm_straddle&version=7")
        .await;
    assert_eq!(old.status, 409, "{}", old.text);
}

#[tokio::test]
async fn a_level_is_told_only_where_its_own_question_was_judged_and_passed() {
    let world = World::new();
    let rule = std::fs::read(world.folder().join("rule.json")).unwrap();
    let sha256 = sha256_hex(&rule);
    let marks = [
        mark("straddle", "fall", true),
        mark("straddle", "rise", false),
    ];
    let marks = json!({"rule_sha256": sha256, "marks": marks});
    std::fs::write(world.folder().join("levels.json"), marks.to_string()).unwrap();
    let (held, id) = started(&world).await;
    let table = held
        .table(&id, &format!("contract=straddle:{OPENS_AT}"))
        .await;
    let needs = |minutes: u64| row(&table, minutes)["needs"].as_array().unwrap().clone();
    let [below, above] = needs(30).try_into().unwrap();
    assert_eq!(
        (&below["way"], &below["missing"]),
        (&json!("below"), &Value::Null)
    );
    assert!(number(&below["paise"]) < OPENS_AT);
    let shut = (&above["paise"], &above["missing"]);
    assert_eq!(shut, (&Value::Null, &json!("level_not_good_enough")));
    let end = table["rows"].as_array().unwrap().last().unwrap();
    let paid_there = json!(OPENS_AT - number(&table["wanted_paise"]));
    assert_eq!(end["needs"][0]["paise"], paid_there);
    let put = held.table(&id, &format!("contract=pe:{OPENS_AT}")).await;
    assert_eq!(row(&put, 30)["needs"][0]["missing"], "level_not_judged_yet");
}
