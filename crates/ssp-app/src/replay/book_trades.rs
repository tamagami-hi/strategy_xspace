use crate::replay::book::{Contract, Exit, Leg, ManualBook};
use crate::replay::grid::MILLIS;
use ssp_core::archive::chain::columns::Side as ChainSide;
use ssp_core::exposure::holding::date_of;
use ssp_core::results::fills::FillReason;
use ssp_core::results::settings::DayOfWeek;
use ssp_core::results::trades::{OptionType, Trade};
use time::Date;

struct Part<'a> {
    leg: &'a Leg,
    lots: i64,
    exit: Option<Exit>,
}

fn option_type(leg: &Leg) -> Option<OptionType> {
    match leg.instrument.contract {
        Contract::Option {
            side: ChainSide::Call,
            ..
        } => Some(OptionType::Ce),
        Contract::Option {
            side: ChainSide::Put,
            ..
        } => Some(OptionType::Pe),
        Contract::Future => None,
    }
}

fn millis(second: u64) -> i64 {
    (second * MILLIS) as i64
}

fn trade(part: &Part<'_>, underlying: &str, date: Date, trade_id: u32) -> Trade {
    let leg = part.leg;
    let entry_date = date_of(leg.entry_second).unwrap_or(date);
    let expiry = leg.instrument.expiry;
    let exit = part.exit;
    Trade {
        trade_id,
        leg: leg.id,
        security_id: leg.security_id.unwrap_or_default(),
        underlying: underlying.to_string(),
        option_type: option_type(leg),
        strike: leg.instrument.strike_paise(),
        expiry: Some(expiry),
        dte: i16::try_from((expiry - entry_date).whole_days()).ok(),
        entry_ts: millis(leg.entry_second),
        exit_ts: exit.map(|exit| millis(exit.second)),
        entry_date,
        weekday: DayOfWeek::of(entry_date),
        side: leg.side,
        quantity: leg.quantity(part.lots),
        entry_price: leg.entry_paise,
        exit_price: exit.map(|exit| exit.price_paise),
        gross_pnl: exit.and_then(|exit| leg.pnl_at(exit.price_paise, exit.lots)),
        spread_slippage: None,
        charges: None,
        net_pnl: None,
        mae: 0,
        mfe: 0,
        holding_seconds: exit
            .and_then(|exit| i32::try_from(exit.second.saturating_sub(leg.entry_second)).ok()),
        exit_reason: match exit {
            Some(_) => FillReason::Signal,
            None => FillReason::TimeExit,
        },
        re_entry_count: 0,
        entry_fill_id: trade_id,
        exit_fill_id: exit.map(|_| trade_id),
        vix_entry: None,
    }
}

pub fn trades_of(book: &ManualBook, underlying: &str, date: Date) -> Vec<Trade> {
    let parts = book.legs().iter().flat_map(|leg| {
        let exits = leg.exits.iter().map(move |exit| Part {
            leg,
            lots: exit.lots,
            exit: Some(*exit),
        });
        let open = (leg.open_lots() > 0).then(|| Part {
            leg,
            lots: leg.open_lots(),
            exit: None,
        });
        exits.chain(open)
    });
    let numbered = parts.zip(1..=u32::MAX);
    numbered
        .map(|(part, id)| trade(&part, underlying, date, id))
        .collect()
}
