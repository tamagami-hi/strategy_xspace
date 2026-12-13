use crate::http::AppState;
use crate::http::candle_days::{STOCK, answer, hidden_message, listed_kinds, reason};
use crate::http::error::ApiError;
use crate::http::stock_lists::{StockLists, stock_exchange};
use axum::Json;
use serde_json::{Value, json};
use ssp_core::candles::calendar::{Calendar, stock_days};
use ssp_core::candles::equity::{EquityLists, Held, equity_place};
use std::path::PathBuf;
use std::sync::Arc;

struct StockRead {
    calendar: Calendar,
    days: Vec<Value>,
    unread: u64,
}

fn spot_of(lists: &EquityLists, held: bool, name: &str, day: time::Date) -> Value {
    if !held {
        return json!(false);
    }
    match lists.held(day, name) {
        Held::Listed => json!(true),
        Held::NotListed => json!(false),
        Held::Refused(_) | Held::Unread => Value::Null,
    }
}

fn read_stock(lists: &StockLists, root: &std::path::Path, name: &str) -> Option<StockRead> {
    let exchange = stock_exchange()?;
    let mut calendar = stock_days(root, name).ok()?;
    let lists = lists.read();
    let mut unread = 0;
    let mut days = Vec::new();
    for day in &calendar.days {
        match (day.spot, lists.held(day.date, name)) {
            (true, Held::Unread) => unread += 1,
            (true, Held::Refused(_)) => {
                let file = equity_place(exchange, day.date).relative();
                calendar.unreadable.push(file);
            }
            _ => {}
        }
        let spot = spot_of(&lists, day.spot, name, day.date);
        if spot == json!(false) && !day.chain && !day.futures {
            continue;
        }
        days.push(json!({
            "date": day.date.to_string(),
            "spot": spot,
            "chain": day.chain,
            "futures": day.futures,
        }));
    }
    Some(StockRead {
        calendar,
        days,
        unread,
    })
}

pub(crate) async fn stock_answer(
    state: &AppState,
    root: PathBuf,
    source: &str,
    name: &str,
) -> Result<Json<Value>, ApiError> {
    state.stock_lists.fill(Some(root.clone()));
    let listed = listed_kinds(state, name)?.contains(&STOCK);
    let lists = Arc::clone(&state.stock_lists);
    let named = name.to_string();
    let read = tokio::task::spawn_blocking(move || read_stock(&lists, &root, &named));
    let read = read.await.map_err(ApiError::internal)?;
    let Some(read) = read else {
        return Ok(Json(answer(source, &Calendar::default(), Vec::new(), None)));
    };
    let mut answered = if listed || read.unread > 0 {
        answer(source, &read.calendar, read.days, None)
    } else {
        let hidden = reason("not_in_catalogue", hidden_message(STOCK, name));
        answer(source, &Calendar::default(), Vec::new(), hidden)
    };
    answered["unread_days"] = json!(read.unread);
    Ok(Json(answered))
}
