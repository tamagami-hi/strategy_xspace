use crate::metrics::support::{Booked, view_day};
use crate::results::daily::DayStatus;
use crate::results::events::Event;
use crate::results::fills::{ChargeComponents, Fill, Side};
use crate::results::support::{charges, fill, key, open_trade, trade};
use crate::results::view::{ViewDay, ViewTrade};
use crate::tables::{BrokeragePlanRow, InstrumentKind};
use time::Date;
use time::macros::date;

pub const HELD: &str = "OPT:NFO:NIFTY:2026-11-03:2500000:CE";
pub const OTHER: &str = "OPT:NFO:NIFTY:2026-11-03:2500000:PE";

pub const PLAN: &str = "Basic Brokerage";
pub const PLAN_STARTS: Date = date!(2026 - 11 - 02);
pub const EARLY: [Date; 2] = [date!(2026 - 10 - 29), date!(2026 - 10 - 30)];

pub fn plan_rows() -> Vec<BrokeragePlanRow> {
    vec![BrokeragePlanRow {
        id: 7,
        name: PLAN.to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        per_order_paise: Some(2_000),
        pct_ppb: None,
        cap_paise: None,
        effective_from: PLAN_STARTS,
        verified: true,
    }]
}

pub fn unpriced() -> ChargeComponents {
    ChargeComponents {
        brokerage: None,
        gst: None,
        ..charges()
    }
}

pub fn filled(fill_id: u32, date: Date, opens: bool, charged: ChargeComponents) -> Fill {
    Fill {
        date,
        opens,
        side: if opens { Side::Sell } else { Side::Buy },
        charges: charged,
        ..fill(fill_id)
    }
}

pub fn closed(trade_id: u32, date: Date, net: Option<i128>) -> ViewTrade {
    let entry_fill_id = trade_id * 2 - 1;
    ViewTrade {
        trade: crate::results::trades::Trade {
            entry_date: date,
            entry_fill_id,
            exit_fill_id: Some(entry_fill_id + 1),
            charges: net.map(|_| 1),
            net_pnl: net,
            ..trade(trade_id)
        },
        pct_slippage: None,
    }
}

pub fn unexited(trade_id: u32, date: Date, held: &str) -> ViewTrade {
    ViewTrade {
        trade: crate::results::trades::Trade {
            entry_date: date,
            entry_fill_id: trade_id * 2 - 1,
            key: key(held),
            ..open_trade(trade_id)
        },
        pct_slippage: None,
    }
}

pub fn day_of(date: Date, gross: Option<i64>, charges: Option<i64>) -> ViewDay {
    let mut viewed = view_day(
        date,
        DayStatus::Traded,
        Some(Booked {
            gross: 0,
            spread: 0,
            pct: 0,
            charges: 0,
        }),
    );
    viewed.day.gross_pnl = gross;
    viewed.day.charges = charges;
    viewed.day.net_pnl = gross.zip(charges).map(|(gross, charges)| gross - charges);
    viewed
}

pub fn gap(date: Date) -> ViewDay {
    view_day(date, DayStatus::NoData, None)
}

pub fn event(date: Date, kind: &str, on: Option<&str>, detail: &str) -> Event {
    Event {
        ts: 0,
        date,
        kind: kind.to_string(),
        leg: Some(0),
        key: on.map(key),
        detail: detail.to_string(),
    }
}

pub struct Late {
    pub days: Vec<ViewDay>,
    pub trades: Vec<ViewTrade>,
    pub fills: Vec<Fill>,
}

pub fn late_plan_run() -> Late {
    let mut fills = Vec::new();
    let mut trades = Vec::new();
    let mut days = Vec::new();
    for (index, date) in EARLY.into_iter().chain([PLAN_STARTS]).enumerate() {
        let trade_id = index as u32 + 1;
        let charged = if date < PLAN_STARTS {
            unpriced()
        } else {
            charges()
        };
        let known = date >= PLAN_STARTS;
        fills.push(filled(trade_id * 2 - 1, date, true, charged));
        fills.push(filled(trade_id * 2, date, false, charged));
        trades.push(closed(trade_id, date, known.then_some(5_000)));
        days.push(day_of(date, Some(1_000), known.then_some(400)));
    }
    Late {
        days,
        trades,
        fills,
    }
}
