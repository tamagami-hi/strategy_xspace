use super::book::{NIFTY_LOT, option, order};
use super::{REPLAYS, registered};
use crate::app::TestApp;
use crate::market_read_margin::indian;
use crate::span_days::{SpanDays, elm_of, nifty_of};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::WIRE_ORDER;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use ssp_core::view::nearest_strike;
use std::path::{Path, PathBuf};
use time::macros::date;

const DAY: &str = "2026-10-26";
const ONE_LEG_LOSS: i64 = NIFTY_LOT * 10_000;
const BOTH_PRICES: i64 = 2 * NIFTY_LOT * 1_000;
const ONE_LEG_ELM: i64 = NIFTY_LOT * 2_500_000 / 50;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples")
}

fn amounts(answer: &Value) -> [Option<i64>; 4] {
    ["span_paise", "elm_paise", "premium_paise", "margin_paise"].map(|key| answer[key].as_i64())
}

#[tokio::test]
async fn a_manual_short_straddle_s_margin_is_worked_out_by_the_span_files() {
    let span = SpanDays::new();
    let archive = examples();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.to_str()),
        ("SSP_SPAN_DIR", span.path().to_str()),
    ];
    let app = TestApp::start_with(&changes).await;
    registered(&app).await;
    let admin = app.admin().await;
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = DayColumns::open(&archive, nifty, date!(2026 - 10 - 26), &WIRE_ORDER).unwrap();
    let expiry = day.expiry_date();
    let frame = day.at_or_before(day.second(0)).unwrap();
    let strikes = day.strikes(frame);
    let strike = strikes[nearest_strike(strikes, day.spot(frame).unwrap()).unwrap()];
    let held = [(strike, "CE"), (strike, "PE")];
    let text = nifty_of(&expiry.to_string(), &held);
    span.span(DAY, "i1", "202610252225", "2026-10-25T22:26", &text);
    span.contract_elm(DAY, &elm_of(&indian(expiry), &held));
    let body = json!({"date": DAY, "underlying": "NIFTY"});
    let opened = app.call(Method::POST, REPLAYS, &admin, Some(body)).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    let id = opened.body["replay_id"].as_str().unwrap();
    let margin = format!("{REPLAYS}/{id}/margin");
    let empty = app.call(Method::GET, &margin, &admin, None).await;
    assert_eq!(empty.status, 200, "{}", empty.text);
    assert_eq!(amounts(&empty.body), [Some(0); 4], "{}", empty.text);
    let expiry = expiry.to_string();
    for kind in ["CE", "PE"] {
        let sold = order(&app, &admin, id, option(kind, &expiry, strike, "sell", 1)).await;
        assert_eq!(sold.status, 200, "{}", sold.text);
    }
    let reply = app.call(Method::GET, &margin, &admin, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let span_paise = ONE_LEG_LOSS + BOTH_PRICES;
    let elm = 2 * ONE_LEG_ELM;
    let expected = [span_paise, elm, 0, span_paise + elm].map(Some);
    assert_eq!(amounts(&reply.body), expected, "{}", reply.text);
    assert_eq!(reply.body["unknown"], json!([]), "{}", reply.text);
    let files = reply.body["files"].as_array().unwrap();
    assert!(
        files.contains(&json!("nsccl.20261026.i1")),
        "{}",
        reply.text
    );
    app.stop().await;
}
