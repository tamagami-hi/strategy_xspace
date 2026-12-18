use crate::http::AppState;
use crate::http::candle_days::{STOCK, answer, hidden_message, listed_kinds, reason, with_expiry};
use crate::http::chain_expiries::ChainExpiries;
use crate::http::error::ApiError;
use crate::http::stock_lists::{StockLists, stock_exchange};
use axum::Json;
use serde_json::{Value, json};
use ssp_core::candles::calendar::{Calendar, chain_dates, stock_days};
use ssp_core::candles::equity::{EquityLists, Held, equity_place};
use ssp_core::exchange::UnderlyingKind;
use std::path::PathBuf;
use std::sync::Arc;

const NO_CASH_CANDLE: &str = "no_cash_candle";
const UNREAD: &str = "unread";
const REFUSED: &str = "refused";

struct StockRead {
    calendar: Calendar,
    days: Vec<Value>,
    unread: u64,
    no_cash: u64,
}

#[derive(Clone, Copy)]
enum Spot {
    Held,
    NoCash,
    Unread,
    Refused,
}

impl Spot {
    fn of(lists: &EquityLists, file: bool, name: &str, day: time::Date) -> Self {
        if !file {
            return Self::NoCash;
        }
        match lists.held(day, name) {
            Held::Listed => Self::Held,
            Held::NotListed => Self::NoCash,
            Held::Refused(_) => Self::Refused,
            Held::Unread => Self::Unread,
        }
    }

    fn shown(self) -> Value {
        match self {
            Self::Held => json!(true),
            Self::NoCash => json!(false),
            Self::Unread | Self::Refused => Value::Null,
        }
    }

    fn unknown(self) -> Option<&'static str> {
        match self {
            Self::Held => None,
            Self::NoCash => Some(NO_CASH_CANDLE),
            Self::Unread => Some(UNREAD),
            Self::Refused => Some(REFUSED),
        }
    }
}

fn read_stock(
    (lists, kept): (&StockLists, &ChainExpiries),
    root: &std::path::Path,
    name: &str,
) -> Option<StockRead> {
    let exchange = stock_exchange()?;
    let mut calendar = stock_days(root, name).ok()?;
    let dates = chain_dates(&calendar.days);
    let expiries = kept.of(root, UnderlyingKind::Stock, name, &dates);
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
    let read = tokio::task::spawn_blocking(move || read_stock((&lists, &kept), &root, &named));
    let read = read.await.map_err(ApiError::internal)?;
    let Some(read) = read else {
        return Ok(Json(answer(source, &Calendar::default(), Vec::new(), None)));
    };
    let (mut answered, no_cash) = if listed || read.unread > 0 {
        (
            answer(source, &read.calendar, read.days, None),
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
