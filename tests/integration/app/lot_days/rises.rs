use super::*;
use crate::app::Auth;
use crate::to_do::{of_kind, told};
use reqwest::Method;
use serde_json::{Value, json};

const RISES: &str = "/api/v1/admin/lot-rises";
const PUT_AWAY: &str = "/api/v1/admin/lot-rises/put-away";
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

fn line(day: &str, symbols: &[&str]) -> Value {
    json!({"kind": "lot_rises", "day": day, "symbols": symbols})
}

fn rise(symbol: &str, (day, first_day): (&str, &str), (was, lot): (i32, i32)) -> Value {
    json!({"symbol": symbol, "day": day, "first_day": first_day, "earliest": null,
        "was": was, "lot": lot})
}

async fn lines(app: &TestApp, count: usize) -> Vec<Value> {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    loop {
        let told = of_kind(app, "lot_rises").await;
        if told.len() == count || tokio::time::Instant::now() > deadline {
            return told;
        }
        tokio::time::sleep(Wait::from_millis(50)).await;
    }
}

async fn listed(app: &TestApp) -> Value {
    let reply = app.call(Method::GET, RISES, &app.admin().await, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

async fn entered(app: &TestApp, symbol: &str, first_day: &str) -> i64 {
    let body = json!({"symbol": symbol, "first_day": first_day, "event": "rights",
        "factor": "1.0667", "source": "NSE circular", "note": ""});
    let admin = app.admin().await;
    let reply = app.call(Method::POST, SPLITS, &admin, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["id"].as_i64().unwrap()
}

async fn put_away(app: &TestApp, auth: &Auth, symbol: &str, day: &str) -> crate::app::Reply {
    let body = json!({"symbol": symbol, "day": day});
    app.call(Method::POST, PUT_AWAY, auth, Some(body)).await
}

async fn read_app(span: &Path, files: i64) -> TestApp {
    let app = app_with_span(START, &fixtures(), span, None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", files).await;
    app
}

#[tokio::test]
async fn the_rises_of_a_day_that_no_split_gives_are_one_line_even_among_falls() {
    let span = TempDir::new().unwrap();
    let others = ["CIPLA", "DLF", "ITC", "LT", "SBIN"];
    let lots = |techm, (gmr, far), infy, bosch, all| {
        let named = [
            ("TECHM", techm, techm),
            ("GMRAIRPORT", gmr, far),
            ("INFY", 700, infy),
            ("BOSCHLTD", bosch, bosch),
        ];
        [&named[..], &others.map(|symbol| (symbol, all, all))[..]].concat()
    };
    let days = [
        ("2026-11-26", lots(600, (500, 250), 700, 25, 200)),
        ("2026-11-27", lots(640, (533, 267), 800, 25, 100)),
        ("2026-12-21", lots(640, (533, 267), 800, 500, 100)),
        ("2026-12-22", lots(640, (533, 267), 800, 500, 130)),
    ];
    for (day, stocks) in &days {
        store(span.path(), day, stocks);
    }
    let app = read_app(span.path(), 4).await;
    let (november, december) = (["GMRAIRPORT", "TECHM"], others);
    let expected = [line("2026-11-27", &november), line("2026-12-22", &december)];
    assert_eq!(lines(&app, 2).await, expected);
    let page = listed(&app).await;
    assert_eq!(page["looked"], true);
    let items = page["items"].as_array().unwrap();
    let friday = ("2026-11-27", "2026-11-30");
    assert_eq!(items[0], rise("GMRAIRPORT", friday, (500, 533)));
    assert_eq!(items[1], rise("TECHM", friday, (600, 640)));
    assert_eq!(items.len(), 7);
    app.stop().await;
}

#[tokio::test]
async fn a_row_explains_the_nearest_rise_alone_and_a_removed_one_explains_none() {
    let span = TempDir::new().unwrap();
    store(span.path(), "2026-12-14", &[("TECHM", 600, 600)]);
    store(span.path(), "2026-12-15", &[("TECHM", 1_200, 1_200)]);
    store(span.path(), "2026-12-21", &[("TECHM", 1_280, 1_280)]);
    let app = read_app(span.path(), 3).await;
    let rights = [line("2026-12-21", &["TECHM"])];
    assert_eq!(
        lines(&app, 1).await,
        rights,
        "beside a split of the week before"
    );
    let mut unread = rise("TECHM", ("2026-12-21", "2026-12-22"), (1_200, 1_280));
    unread["earliest"] = json!("2026-12-17");
    assert_eq!(
        listed(&app).await["items"],
        json!([unread]),
        "no file of 16 to 18 December"
    );
    let proposed = of_kind(&app, "split_to_confirm").await;
    assert_eq!(proposed.len(), 1);
    let row = entered(&app, "TECHM", "2026-12-22").await;
    assert_eq!(of_kind(&app, "lot_rises").await, [Value::Null; 0]);
    let admin = app.admin().await;
    let removing = format!("{SPLITS}/{row}");
    let removed = app.call(Method::DELETE, &removing, &admin, None).await;
    assert_eq!(removed.status, 204, "{}", removed.text);
    assert_eq!(of_kind(&app, "lot_rises").await, rights, "once removed");
    let split = format!("{SPLITS}/{}", proposed[0]["split"]["id"]);
    let removed = app.call(Method::DELETE, &split, &admin, None).await;
    assert_eq!(removed.status, 204, "{}", removed.text);
    assert_eq!(
        of_kind(&app, "lot_rises").await,
        rights,
        "a proposal refused"
    );
    app.stop().await;
}

#[tokio::test]
async fn a_split_beside_a_row_of_another_event_is_told_since_it_is_not_proposed() {
    let span = TempDir::new().unwrap();
    store(span.path(), "2026-12-15", &[("TECHM", 640, 640)]);
    store(span.path(), "2026-12-16", &[("TECHM", 640, 640)]);
    let app = read_app(span.path(), 2).await;
    entered(&app, "TECHM", "2026-12-10").await;
    store(span.path(), "2026-12-17", &[("TECHM", 1_280, 1_280)]);
    looked_again(&app).await;
    files_read(&app, "nse", 3).await;
    looked_again(&app).await;
    let doubled = [line("2026-12-17", &["TECHM"])];
    assert_eq!(lines(&app, 1).await, doubled);
    assert_eq!(of_kind(&app, "split_to_confirm").await.len(), 1);
    let split = json!({"symbol": "TECHM", "first_day": "2026-12-18", "new_shares": 2,
        "old_shares": 1, "kind": "split", "source": "NSE circular", "note": ""});
    let admin = app.admin().await;
    let reply = app.call(Method::POST, SPLITS, &admin, Some(split)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    assert_eq!(of_kind(&app, "lot_rises").await, [Value::Null; 0]);
    app.stop().await;
}

#[tokio::test]
async fn a_rise_that_was_no_split_is_put_away_once_by_name_and_audited() {
    let span = TempDir::new().unwrap();
    store(
        span.path(),
        "2026-11-26",
        &[("LT", 100, 100), ("DLF", 100, 100)],
    );
    store(
        span.path(),
        "2026-11-27",
        &[("LT", 130, 130), ("DLF", 130, 130)],
    );
    let app = read_app(span.path(), 2).await;
    let day = "2026-11-27";
    assert_eq!(lines(&app, 1).await, [line(day, &["DLF", "LT"])]);
    let admin = app.admin().await;
    let ben = app.user(&admin, "ben").await;
    assert_eq!(put_away(&app, &ben, "LT", day).await.status, 403);
    let done = put_away(&app, &admin, "LT", day).await;
    assert_eq!(done.status, 204, "{}", done.text);
    assert_eq!(of_kind(&app, "lot_rises").await, [line(day, &["DLF"])]);
    let left = [rise("DLF", (day, "2026-11-30"), (100, 130))];
    assert_eq!(listed(&app).await["items"], json!(left));
    for (symbol, day) in [("LT", day), ("DLF", "2026-11-26"), ("SBIN", day)] {
        let refused = put_away(&app, &admin, symbol, day).await;
        assert_eq!(refused.status, 409, "{symbol} {day}: {}", refused.text);
    }
    let kept: (String, Date, String, bool) = sqlx::query_as(
        "select p.symbol, p.day, u.username, p.put_away_at is not null \
         from lot_rises_put_away p join users u on u.id = p.put_away_by",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let friday = date!(2026 - 11 - 27);
    assert_eq!(kept, ("LT".into(), friday, "admin".into(), true));
    let detail = json!({"symbol": "LT", "day": day, "was": 100, "lot": 130});
    assert_eq!(audited(&app, "lot_rise_put_away").await, [detail]);
    assert_eq!(put_away(&app, &admin, "DLF", day).await.status, 204);
    assert_eq!(of_kind(&app, "lot_rises").await, [Value::Null; 0]);
    app.stop().await;
}

#[tokio::test]
async fn before_the_first_look_no_rise_is_told_and_the_page_says_so() {
    let app = TestApp::start().await;
    let kinds = told(&app, &app.admin().await).await;
    assert!(
        kinds.iter().all(|each| each["kind"] != "lot_rises"),
        "{kinds:?}"
    );
    assert_eq!(listed(&app).await, json!({"looked": false, "items": []}));
    let admin = app.admin().await;
    let early = put_away(&app, &admin, "LT", "2026-11-27").await;
    assert_eq!(early.status, 409, "{}", early.text);
    app.stop().await;
}

async fn sessions_table(app: &TestApp, rename: &'static str) {
    sqlx::query(rename).execute(&app.pool).await.unwrap();
}

#[tokio::test]
async fn a_look_that_fails_leaves_what_the_last_one_found_and_the_next_one_tells_more() {
    let span = TempDir::new().unwrap();
    store(span.path(), "2026-11-26", &[("LT", 100, 100)]);
    store(span.path(), "2026-11-27", &[("LT", 130, 130)]);
    let app = read_app(span.path(), 2).await;
    let first = line("2026-11-27", &["LT"]);
    assert_eq!(lines(&app, 1).await, std::slice::from_ref(&first));
    let away = "alter table full_weekend_sessions rename to elsewhere";
    sessions_table(&app, away).await;
    store(span.path(), "2026-12-21", &[("LT", 143, 143)]);
    looked_again(&app).await;
    files_read(&app, "nse", 3).await;
    looked_again(&app).await;
    assert_eq!(
        of_kind(&app, "lot_rises").await,
        std::slice::from_ref(&first)
    );
    let back = "alter table elsewhere rename to full_weekend_sessions";
    sessions_table(&app, back).await;
    looked_again(&app).await;
    assert_eq!(lines(&app, 2).await, [first, line("2026-12-21", &["LT"])]);
    app.stop().await;
}
