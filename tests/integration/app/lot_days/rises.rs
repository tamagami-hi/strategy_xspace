use super::*;
use crate::to_do::of_kind;
use reqwest::Method;
use serde_json::{Value, json};

const SPLITS: &str = "/api/v1/admin/stock-splits";

type Lots = (&'static str, i32, i32);

fn row(kind: &'static str, symbol: &'static str, (expiry, lot): (Date, i32)) -> NseRow<'static> {
    NseRow {
        kind,
        symbol,
        expiry,
        lot,
    }
}

fn contracts((symbol, near, far): Lots) -> [NseRow<'static>; 3] {
    let (december, january) = (date!(2026 - 12 - 29), date!(2027 - 01 - 26));
    [
        row("FUTSTK", symbol, (december, near)),
        row("OPTSTK", symbol, (december, near)),
        row("FUTSTK", symbol, (january, far)),
    ]
}

fn store(span: &Path, day: &str, stocks: &[Lots]) {
    let index = ["OPTIDX", "FUTIDX"].map(|kind| row(kind, "NIFTY", (date!(2026 - 12 - 29), 65)));
    let rows: Vec<NseRow<'_>> = stocks
        .iter()
        .copied()
        .flat_map(contracts)
        .chain(index)
        .collect();
    store_day(span, day, Some(&gzipped(&nse_text(&rows))));
}

fn rise(symbol: &str, day: &str, was: i32, lot: i32) -> Value {
    json!({"kind": "lot_rise", "symbol": symbol, "day": day, "was": was, "lot": lot})
}

async fn rises_told(app: &TestApp, count: usize) -> Vec<Value> {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    loop {
        let told = of_kind(app, "lot_rise").await;
        if told.len() == count || tokio::time::Instant::now() > deadline {
            return told;
        }
        tokio::time::sleep(Wait::from_millis(50)).await;
    }
}

async fn entered(app: &TestApp, symbol: &str, first_day: &str) -> i64 {
    let body = json!({"symbol": symbol, "first_day": first_day, "new_shares": 16,
        "old_shares": 15, "kind": null, "source": "NSE circular", "note": ""});
    let admin = app.admin().await;
    let reply = app.call(Method::POST, SPLITS, &admin, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["id"].as_i64().unwrap()
}

#[tokio::test]
async fn a_rise_no_split_gives_is_told_until_a_row_near_it_is_entered() {
    let span = TempDir::new().unwrap();
    let quiet = [("CIPLA", 100, 100), ("DLF", 100, 100), ("LT", 100, 100)];
    let before = [
        ("TECHM", 600, 600),
        ("GMRAIRPORT", 500, 250),
        ("INFY", 700, 700),
        ("BOSCHLTD", 25, 25),
        ("ITC", 3_100, 3_100),
    ];
    let rights = [
        ("TECHM", 640, 640),
        ("GMRAIRPORT", 533, 267),
        ("INFY", 700, 800),
        ("BOSCHLTD", 25, 25),
        ("ITC", 3_100, 3_100),
    ];
    let split = [
        ("TECHM", 640, 640),
        ("GMRAIRPORT", 533, 267),
        ("INFY", 700, 800),
        ("BOSCHLTD", 500, 500),
        ("ITC", 2_900, 2_900),
    ];
    let mut revised = split;
    revised[0] = ("TECHM", 650, 650);
    let raised = quiet.map(|(symbol, near, far)| (symbol, near + 30, far + 30));
    let days = [
        ("2026-11-26", before, quiet),
        ("2026-11-27", rights, quiet),
        ("2026-12-21", split, quiet),
        ("2026-12-22", revised, raised),
    ];
    for (day, stocks, others) in days {
        store(span.path(), day, &[&stocks[..], &others[..]].concat());
    }
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 4).await;
    let gmr = rise("GMRAIRPORT", "2026-11-27", 500, 533);
    let techm = rise("TECHM", "2026-11-27", 600, 640);
    assert_eq!(rises_told(&app, 2).await, [gmr.clone(), techm]);
    let row = entered(&app, "TECHM", "2026-11-30").await;
    entered(&app, "GMRAIRPORT", "2026-12-09").await;
    assert_eq!(of_kind(&app, "lot_rise").await, std::slice::from_ref(&gmr));
    let admin = app.admin().await;
    let removing = format!("{SPLITS}/{row}");
    let removed = app.call(Method::DELETE, &removing, &admin, None).await;
    assert_eq!(removed.status, 204, "{}", removed.text);
    assert_eq!(
        of_kind(&app, "lot_rise").await,
        [gmr],
        "a removed row still answers for its stock"
    );
    app.stop().await;
}
