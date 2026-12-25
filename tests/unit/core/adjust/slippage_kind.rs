use super::{Run, trade_kind};
use crate::adjust::support::run;
use crate::exchange::Exchange;
use crate::instrument::InstrumentKey;
use crate::results::fills::{ChargeComponents, DecisionPrices, Fill, FillReason, Side};
use crate::results::settings::DayOfWeek;
use crate::results::trades::Trade;
use crate::tables::InstrumentKind::{
    self, EquityDelivery, EquityIntraday, IndexFuture, IndexOption, StockFuture, StockOption,
};
use time::Date;
use time::macros::date;

fn key() -> InstrumentKey {
    InstrumentKey::parse("EQ:NSE:M&M").unwrap()
}

const ENTRY: Date = date!(2026 - 10 - 29);
const LATER: Date = date!(2026 - 10 - 30);

fn exit(date: Date, unfilled_at_close: bool) -> Fill {
    Fill {
        fill_id: 2,
        ts: 0,
        date,
        decision_ts: 0,
        key: key(),
        leg: 0,
        side: Side::Sell,
        opens: false,
        quantity: 1,
        lots: 1,
        lot_size: 1,
        lot_size_verified: true,
        fill_price: 100,
        decision: DecisionPrices {
            ltp: None,
            bid: None,
            ask: None,
        },
        spread_slippage: None,
        charges: ChargeComponents::default(),
        fill_delay_seconds: 0,
        filled_at_decision_touch: false,
        unfilled_at_close,
        displayed_qty: None,
        exceeded_displayed_qty: false,
        settlement_approximate: false,
        reason: FillReason::StopLoss,
    }
}

fn trade(expiry: Option<Date>) -> Trade {
    Trade {
        trade_id: 1,
        leg: 0,
        key: key(),
        underlying: "M&M".into(),
        option_type: None,
        strike: None,
        expiry,
        dte: None,
        entry_ts: 0,
        exit_ts: None,
        entry_date: ENTRY,
        weekday: DayOfWeek::of(ENTRY),
        side: Side::Buy,
        quantity: 1,
        entry_price: 100,
        exit_price: None,
        gross_pnl: None,
        spread_slippage: None,
        charges: None,
        net_pnl: None,
        mae: 0,
        mfe: 0,
        holding_seconds: None,
        exit_reason: FillReason::StopLoss,
        re_entry_count: 0,
        entry_fill_id: 1,
        exit_fill_id: Some(2),
        vix_entry: None,
    }
}

fn kind_of(exit: Option<&Fill>, run: InstrumentKind) -> InstrumentKind {
    trade_kind(&trade(None), exit, run)
}

#[test]
fn an_equity_trade_is_charged_by_when_it_closed_not_by_the_run_s_strategy_type() {
    assert_eq!(
        kind_of(Some(&exit(ENTRY, false)), EquityDelivery),
        EquityIntraday
    );
    assert_eq!(
        kind_of(Some(&exit(LATER, false)), EquityDelivery),
        EquityDelivery
    );
    assert_eq!(
        kind_of(Some(&exit(ENTRY, false)), EquityIntraday),
        EquityIntraday
    );
}

#[test]
fn an_equity_trade_with_no_charged_exit_stays_delivery() {
    assert_eq!(kind_of(None, EquityDelivery), EquityDelivery);
    let mut at_the_last_trade = exit(ENTRY, true);
    at_the_last_trade.charges.stt = Some(0);
    assert_eq!(
        kind_of(Some(&at_the_last_trade), EquityDelivery),
        EquityIntraday
    );
    assert_eq!(
        kind_of(Some(&exit(ENTRY, true)), EquityDelivery),
        EquityDelivery
    );
}

#[test]
fn a_stock_future_beside_an_equity_keeps_its_own_kind_when_it_closes_the_same_day() {
    let future = trade(Some(date!(2026 - 11 - 24)));
    let closed = exit(ENTRY, false);
    assert_eq!(
        trade_kind(&future, Some(&closed), EquityDelivery),
        StockFuture
    );
}

#[test]
fn an_option_trade_is_a_stock_option_in_a_stock_s_run_and_an_index_option_otherwise() {
    let mut option = trade(Some(date!(2026 - 11 - 24)));
    option.option_type = Some(crate::results::trades::OptionType::Pe);
    let closed = exit(ENTRY, false);
    for run in [StockOption, StockFuture, EquityIntraday, EquityDelivery] {
        assert_eq!(trade_kind(&option, Some(&closed), run), StockOption);
    }
    for run in [IndexOption, IndexFuture] {
        assert_eq!(trade_kind(&option, Some(&closed), run), IndexOption);
    }
}

#[test]
fn a_stock_future_on_bfo_is_charged_on_bse_from_its_key() {
    let keyed = |text: &str| Fill {
        key: InstrumentKey::parse(text).unwrap(),
        ..exit(ENTRY, false)
    };
    let on_nse = run(false);
    assert_eq!(
        on_nse.charged_on(&keyed("SFUT:BFO:INFY:2026-11-26")),
        Exchange::Bse
    );
    for text in ["SFUT:NFO:INFY:2026-11-24", "EQ:NSE:INFY"] {
        assert_eq!(on_nse.charged_on(&keyed(text)), Exchange::Nse, "{text}");
    }
    let on_bse = Run {
        exchange: Exchange::Bse,
        ..run(false)
    };
    let sensex = keyed("OPT:BFO:SENSEX:2026-10-29:8200000:PE");
    assert_eq!(on_bse.charged_on(&sensex), Exchange::Bse);
}
