use super::*;
use crate::adjust::support::{daily, run};
use crate::adjust::view::{Stored, adjust};
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{
    Column, PriceField, QuantityField, Side as ChainSide, WIRE_ORDER,
};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{day, day_identity, fixtures};
use crate::costs::units::NANO;
use crate::registry::log::read_log;
use crate::results::settings::{Settings, SlippageScope};
use crate::results::trades::OptionType;
use crate::sim::quote::Quote;
use crate::view::View;
use std::sync::Arc;

const AT_SEEN_PRICES: i64 = (10_200 - 10_600) * 65;
const HALF_PERCENT: i64 = 5_000_000;

fn percent(ppb: i64) -> Settings {
    Settings {
        slippage_pct_ppb: Some(ppb),
        slippage_scope: SlippageScope::EveryFill,
        ..Settings::default()
    }
}

#[test]
fn the_decomposition_identity_holds_on_candle_fills_at_any_slippage_with_or_without_a_percentage() {
    for (x, slippage, gross) in [(0, 3_250, -29_250), (X, 9_750, -35_750)] {
        let day = sold_then_exited(x, FillReason::StopLoss, frame(1, 3));
        let trade = &day.trades[0];
        assert_eq!(
            (trade.spread_slippage, trade.gross_pnl),
            (Some(slippage), Some(gross)),
            "x {x}"
        );
        let days = [daily(day.fills[0].date, &day, Some(5), None, None)];
        let stored = Stored {
            fills: &day.fills,
            trades: &day.trades,
            days: &days,
            path: &[],
        };
        for settings in [Settings::default(), percent(HALF_PERCENT)] {
            let view = adjust(&stored, &settings, &run(true));
            assert_eq!((view.days.len(), view.trades.len()), (1, 1));
            let (sold, bought) = (
                i128::from(10_150 - i64::from(x)),
                i128::from(10_600 + i64::from(x)),
            );
            let tick = 5 * NANO;
            let pct = settings.slippage_pct_ppb.map(|ppb| {
                let ppb = i128::from(ppb);
                let sold_at = (sold * (NANO - ppb)).div_euclid(tick) * tick;
                let bought_at = -(-(bought * (NANO + ppb))).div_euclid(tick) * tick;
                (sold * NANO - sold_at + bought_at - bought * NANO) * 65
            });
            assert_eq!(view.trades[0].pct_slippage, pct, "x {x}");
            let kept = &view.days[0];
            assert!(kept.kept);
            let day_net = AT_SEEN_PRICES
                - slippage
                - kept.pct_slippage.unwrap_or(0)
                - kept.day.charges.unwrap();
            assert_eq!(kept.day.net_pnl, Some(day_net), "x {x} {settings:?}");
            let t = &view.trades[0].trade;
            let trade_net = i128::from(AT_SEEN_PRICES - slippage) * NANO
                - pct.unwrap_or(0)
                - t.charges.unwrap();
            assert_eq!(t.net_pnl, Some(trade_net), "x {x} {settings:?}");
        }
    }
}

fn prices_only(full: &DayColumns, frames: usize) -> DayColumns {
    let identity = ChainIdentity {
        underlying: full.underlying(),
        date: full.date(),
        expiry_date: full.expiry_date(),
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let axes: Vec<&[i64]> = (0..frames).map(|frame| full.strikes(frame)).collect();
    let rows = (0..frames).map(|frame| (full.timestamp_ms(frame), frame as u32));
    let columns = [Column::Price(PriceField::Ltp)];
    let mut assembly = DayAssembly::new(identity, &columns, rows, &axes);
    assembly.allocate();
    for frame in 0..frames {
        assembly.set_spot(frame, full.spot(frame));
        for position in 0..full.width(frame) {
            for side in [ChainSide::Call, ChainSide::Put] {
                let ltp = full.price(frame, side, PriceField::Ltp, position);
                assembly.set_price(frame, side, PriceField::Ltp, position, ltp);
            }
        }
    }
    assembly.finish()
}

#[test]
fn on_a_day_of_last_prices_alone_a_quote_reads_the_price_and_no_wait_reads_oi_or_volume() {
    let (root, underlying, on) = day_identity(day("archive", "NIFTY", "2026-09-01"));
    let full = DayColumns::open(&root, underlying, on, &WIRE_ORDER).unwrap();
    let prices = prices_only(&full, 2);
    for column in [
        Column::Price(PriceField::Bid),
        Column::Price(PriceField::Ask),
        Column::Quantity(QuantityField::Oi),
        Column::Quantity(QuantityField::Volume),
    ] {
        assert!(!prices.holds(column), "{column:?}");
    }
    let bytes = std::fs::read(fixtures().join("registry/registry.v1.log")).unwrap();
    let ids = read_log(&bytes).registry;
    let mut view = View::new(Arc::new(prices), &ids);
    let (first, next) = (full.second(0), full.second(1));
    view.advance(first);
    let snapshot = view.latest().unwrap();
    let ce = Instrument::option(
        snapshot.security_id(ChainSide::Call, 2).unwrap(),
        OptionType::Ce,
        snapshot.strikes()[2],
        snapshot.expiry_date(),
    );
    let ltp = |frame| full.price(frame, ChainSide::Call, PriceField::Ltp, 2);
    let only_the_price = Quote {
        second: first,
        ltp: ltp(0),
        bid: None,
        ask: None,
        bid_qty: 0,
        ask_qty: 0,
        oi: None,
        volume: None,
    };
    assert_eq!(Quotes::at(&view, &ce, first), Some(only_the_price));
    let mut context = context();
    context.date = on;
    context.close_second = next + 60;
    context.model = Model::Candle { slippage_paise: X };
    let mut sim = Sim::new(context, "NIFTY", 1, 1);
    sim.decide(&view, first, order(ce, 0, Side::Sell, FillReason::Entry))
        .unwrap();
    view.advance(next);
    sim.fill_pending(&view, next);
    let filled: Vec<_> = sim
        .close_day()
        .fills
        .iter()
        .map(|fill| (fill.ts, fill.fill_price, fill.decision.ltp))
        .collect();
    assert_eq!(filled, [(ms(next), ltp(1).unwrap() - 50, ltp(0))]);
}
