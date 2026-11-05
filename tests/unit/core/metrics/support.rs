use crate::results::daily::{DailyRow, DataSource, DayStatus};
use crate::results::settings::DayOfWeek;
use crate::results::view::ViewDay;
use std::collections::BTreeMap;
use time::Date;

const PSR_BENCHMARK_START: &str = "  \"psr_benchmark\": {";
const PSR_BENCHMARK_END: &str = "\n  },\n";

pub fn without_psr_benchmark(text: &str) -> String {
    let start = text.find(PSR_BENCHMARK_START).expect("the new key");
    let length = text[start..].find(PSR_BENCHMARK_END).expect("its end");
    let end = start + length + PSR_BENCHMARK_END.len();
    [&text[..start], &text[end..]].concat()
}

pub struct Booked {
    pub gross: i64,
    pub spread: i64,
    pub pct: i64,
    pub charges: i64,
}

pub fn view_day(date: Date, status: DayStatus, booked: Option<Booked>) -> ViewDay {
    let traded = status == DayStatus::Traded || status == DayStatus::Filtered;
    let money = |value: fn(&Booked) -> i64| match (&booked, status.is_gap()) {
        (_, true) => None,
        (Some(booked), false) => Some(value(booked)),
        (None, false) => Some(0),
    };
    let net = money(|b| b.gross - b.pct - b.charges);
    let kept = matches!(status, DayStatus::Traded | DayStatus::NoTrade);
    ViewDay {
        day: DailyRow {
            date,
            status,
            trades: if traded { 2 } else { 0 },
            gross_pnl: money(|b| b.gross),
            spread_slippage: money(|b| b.spread),
            charges: money(|b| b.charges),
            net_pnl: net,
            max_open_profit: 0,
            max_open_loss: 0,
            max_profit_ts: None,
            max_loss_ts: None,
            dte_nearest: Some(1),
            weekday: DayOfWeek::of(date),
            first_entry_ts: None,
            vix_open: None,
            vix_entry: None,
            vix_close: None,
            regime_labels: BTreeMap::new(),
            spot_open: None,
            spot_close: None,
            gaps: 0,
            data_source: (!status.is_gap()).then_some(DataSource::Archive),
        },
        kept,
        removed_by: (status == DayStatus::Filtered).then(|| "dte".to_string()),
        pct_slippage: money(|b| b.pct),
    }
}

pub fn traded(date: Date, gross: i64, spread: i64, pct: i64, charges: i64) -> ViewDay {
    view_day(
        date,
        DayStatus::Traded,
        Some(Booked {
            gross,
            spread,
            pct,
            charges,
        }),
    )
}

pub fn net_day(date: Date, net: i64) -> ViewDay {
    traded(date, net, 0, 0, 0)
}
