use crate::http::AppState;
use crate::http::candle_days::{STOCK, answer, hidden_message, listed_kinds, reason, with_expiry};
use crate::http::error::ApiError;
use crate::http::runs_from::{Judge, with_runs_from};
use crate::http::stock_lists::{StockLists, stock_exchange};
use axum::Json;
use serde_json::{Value, json};
use ssp_core::candles::calendar::{Calendar, chain_dates, stock_days};
use ssp_core::candles::equity::equity_place;
use ssp_core::catalogue::runs_from::RunsFrom;
use ssp_core::exchange::UnderlyingKind;
use ssp_core::feed::stock_spot::StockSpot as Spot;
use std::path::PathBuf;
use std::sync::Arc;

struct StockRead {
    calendar: Calendar,
    days: Vec<Value>,
    unread: u64,
    no_cash: u64,
    runs_from: Option<RunsFrom>,
}

fn read_stock(lists: &StockLists, judge: Judge<'_>, name: &str) -> Option<StockRead> {
    let root = judge.root;
    let exchange = stock_exchange()?;
    let mut calendar = stock_days(root, name).ok()?;
    let dates = chain_dates(&calendar.days);
    let expiries = judge.kept.of(root, UnderlyingKind::Stock, name, &dates);
    let runs_from = judge.stock(name, &calendar.days, &expiries);
    let lists = lists.read();
    let (mut unread, mut no_cash) = (0, 0);
    let mut days = Vec::new();
    for day in &calendar.days {
        let spot = Spot::of(&lists, day.spot, name, day.date);
        match spot {
            Spot::NoCash if !day.chain && !day.futures => continue,
            Spot::NoCash => no_cash += 1,
            Spot::Unread => unread += 1,
            Spot::Refused => {
                let file = equity_place(exchange, day.date).relative();
                calendar.unreadable.push(file);
            }
            Spot::Held => {}
        }
        let view = json!({
            "date": day.date.to_string(),
            "spot": spot.shown(),
            "spot_unknown": spot.unknown(),
            "chain": day.chain,
            "futures": day.futures,
        });
        days.push(with_expiry(view, expiries.get(&day.date)));
    }
    Some(StockRead {
        calendar,
        days,
        unread,
        no_cash,
        runs_from,
    })
}

pub(crate) async fn stock_answer(
    state: &AppState,
    root: PathBuf,
    source: &str,
    name: &str,
) -> Result<Json<Value>, ApiError> {
    state.stock_lists.fill(state.db.clone());
    let listed = listed_kinds(state, name)?.contains(&STOCK);
    let lists = Arc::clone(&state.stock_lists);
    let kept = Arc::clone(&state.chain_expiries);
    let named = name.to_string();
    let catalogues = Arc::clone(&state.catalogues);
    let read = tokio::task::spawn_blocking(move || {
        let judge = Judge {
            catalogues: &catalogues,
            root: &root,
            kept: &kept,
        };
        read_stock(&lists, judge, &named)
    });
    let read = read.await.map_err(ApiError::internal)?;
    let Some(read) = read else {
        return Ok(Json(answer(source, &Calendar::default(), Vec::new(), None)));
    };
    let (mut answered, no_cash) = if listed || read.unread > 0 {
        (
            with_runs_from(
                answer(source, &read.calendar, read.days, None),
                read.runs_from,
            ),
            read.no_cash,
        )
    } else {
        let hidden = reason("not_in_catalogue", hidden_message(STOCK, name));
        (answer(source, &Calendar::default(), Vec::new(), hidden), 0)
    };
    answered["unread_days"] = json!(read.unread);
    answered["no_cash_days"] = json!(no_cash);
    Ok(Json(answered))
}
