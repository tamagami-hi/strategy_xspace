use super::*;
use crate::admin_rows::read_admin_rows;
use crate::check_whatif::tests::{Place, what_if};
use crate::check_whatif_redraw::tests::copy;
use crate::check_whatif_shares::tests::lent;
use ssp_core::results::json::read_json;
use std::fs;
use time::macros::date;

const WEIGHTS: &str = "date,symbol,weight_percent,source\n\
    2020-11-27,RELIANCE,11.5,a list\n\
    2020-11-27,HDFCBANK,9.5,a list\n";
const MEMBERS: &str = "symbol,company,from_date,to_date,server_symbol,note\n\
    HDFCBANK,\"A bank, Ltd\",2019-01-01,,M&M,\n";
const DAYS: [Date; 3] = [
    date!(2020 - 12 - 29),
    date!(2020 - 12 - 30),
    date!(2021 - 01 - 05),
];

fn run(place: &Place) -> Value {
    let rows = read_admin_rows(&place.path("admin.json")).unwrap();
    let inputs = MarketInputs {
        data: place.path("data"),
        sessions: rows.sessions,
        rates: rows.rates,
        again: None,
    };
    let going_on = AtomicBool::new(false);
    write(&place.path("candles"), &inputs, &rows.holidays, &going_on)
}

#[test]
fn the_nightly_scan_adds_the_shares_days_where_their_folder_stands() {
    let place = Place::new();
    let candles = place.path("candles");
    copy(&what_if(), &candles);
    let year = what_if().parent().unwrap().join("YEAR");
    lent::lend_shares(&year, &candles, &DAYS[..2]);
    assert_eq!(run(&place), Value::Null);
    let folder = place.path("data/whatif/shares");
    fs::create_dir_all(&folder).unwrap();
    assert!(
        run(&place)["error"]
            .as_str()
            .unwrap()
            .contains("weights.csv")
    );
    fs::write(folder.join("weights.csv"), WEIGHTS).unwrap();
    fs::write(folder.join("members.csv"), MEMBERS).unwrap();
    let first = run(&place);
    let each = json!({"HDFCBANK": 2, "RELIANCE": 2, "banks": 2});
    assert_eq!((&first["each"], &first["days_added"]), (&each, &json!(6)));
    assert!(are_new(&first) && first["left_out"][0]["days"].as_u64() > Some(0));
    lent::lend_shares(&year, &candles, &DAYS[2..]);
    let second = run(&place);
    assert_eq!(second["days_added"], json!(3));
    assert_eq!(second["last_day"], json!("2021-01-05"));
    let told: Value = read_json(&folder.join(TOLD)).unwrap();
    let movers = json!(["HDFCBANK", "RELIANCE", "banks"]);
    assert_eq!(told, json!({"movers": movers, "last_day": "2021-01-05"}));
    let third = run(&place);
    assert!(!are_new(&third), "{third}");
}
