use super::{ManualRows, quote_with};
use crate::replay::alert_market::OptionPricing;
use crate::replay::book::{Contract, Instrument};
use crate::replay::day::Priced;
use crate::replay::payoff::unit_delta;
use crate::replay::payoff_market::{Market, Tables};
use crate::replay::refusal::Refusal;
use crate::replay::rules::{Asked, RuleMarket, Walk};
use ssp_core::archive::chain::columns::{PriceField, Side as ChainSide};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::candles::frame::Cell;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::results::fills::Side;
use ssp_core::spec::guard::Reading;
use ssp_core::view::{Holds, View};
use std::sync::Arc;

pub(in crate::replay) struct DayMarket<'a, D> {
    pub rows: &'a ManualRows,
    pub view: &'a View<D>,
    pub quotes: Option<&'a View<Arc<DayColumns>>>,
}

type Points = [Option<i64>; 4];

fn walked(cell: &Cell, high_first: bool) -> Points {
    let (first, second) = match high_first {
        true => (cell.high(), cell.low()),
        false => (cell.low(), cell.high()),
    };
    [cell.open(), first, second, cell.close()]
}

impl<D: Holds> DayMarket<'_, D> {
    fn tables(&self) -> Tables<'_> {
        Tables {
            rates: &self.rows.rates,
            sessions: &self.rows.sessions,
            date: self.rows.date,
            exchange: self.rows.exchange,
        }
    }

    fn premium_at(&self, instrument: &Instrument, second: u64) -> Option<i64> {
        match instrument.contract {
            Contract::Future => quote_with(self.rows, self.view, second, instrument)
                .ok()
                .map(|quote| quote.price_paise),
            Contract::Option { side, strike_paise } => {
                let snapshot = self.view.at(second)?;
                if snapshot.expiry_date() != instrument.expiry {
                    return None;
                }
                let position = snapshot.position_of(strike_paise)?;
                snapshot.price(side, PriceField::Ltp, position)
            }
        }
    }

    fn frame_delta(&self, side: ChainSide, strike: i64, second: u64) -> Option<f64> {
        let snapshot = self.quotes?.at(second)?;
        let market = Market::of_frame(&snapshot, &self.tables(), &[(side, strike)]);
        unit_delta(&market, side, strike)
    }

    fn second_walk(&self, asked: &Asked<'_>, second: u64) -> Walk {
        let Some(premium) = self.premium_at(asked.instrument, second) else {
            return Walk::default();
        };
        let spot = asked.spot.then(|| self.spot_at(second)).flatten();
        let delta = match asked.instrument.contract {
            Contract::Option { side, strike_paise } if asked.delta => {
                self.frame_delta(side, strike_paise, second)
            }
            _ => None,
        };
        Walk {
            acting: vec![Reading {
                premium,
                spot,
                delta,
            }],
            close: None,
        }
    }

    fn candle_walk(
        &self,
        day: &CandleReplayDay,
        asked: &Asked<'_>,
        (side, strike): (ChainSide, i64),
        second: u64,
    ) -> Walk {
        let frame = day
            .closed_by(second)
            .filter(|frame| day.second(*frame) == second);
        let position = day.strikes().binary_search(&strike).ok();
        let held = frame
            .zip(position)
            .filter(|_| day.expiry() == Some(asked.instrument.expiry));
        let Some(cell) = held.and_then(|(frame, position)| day.leg(frame, side, position)) else {
            return Walk::default();
        };
        let spot = frame.map(|frame| day.spot(frame)).unwrap_or_default();
        let premiums = walked(&cell, asked.side == Side::Sell);
        let spots = walked(&spot, !asked.bullish);
        let delta = asked
            .delta
            .then(|| {
                let market = Market::of_candles(day, second, &self.tables());
                unit_delta(&market, side, strike)
            })
            .flatten();
        let on_spot = |price: Option<i64>| price.filter(|_| asked.spot);
        let last = premiums.len() - 1;
        let acting = premiums
            .iter()
            .zip(spots)
            .enumerate()
            .filter_map(|(point, (premium, spot))| {
                Some(Reading {
                    premium: (*premium)?,
                    spot: on_spot(spot),
                    delta: delta.filter(|_| point == last),
                })
            })
            .collect();
        let close = cell.close().map(|premium| Reading {
            premium,
            spot: on_spot(spot.close()),
            delta,
        });
        Walk { acting, close }
    }
}

impl<D: Holds> RuleMarket for DayMarket<'_, D> {
    fn walk(&self, asked: &Asked<'_>, second: u64) -> Walk {
        match (&self.rows.pricing, asked.instrument.contract) {
            (OptionPricing::Candles(day), Contract::Option { side, strike_paise }) => {
                self.candle_walk(day, asked, (side, strike_paise), second)
            }
            _ => self.second_walk(asked, second),
        }
    }

    fn spot_at(&self, second: u64) -> Option<i64> {
        if let Some(spot) = self.rows.priced.spot_at(self.view, second) {
            return Some(spot);
        }
        match self.rows.priced {
            Priced::Chain => {
                let latest = self.view.latest()?;
                let columns = latest.columns();
                columns.spot(columns.at_or_before(second)?)
            }
            Priced::Stock { .. } | Priced::Spots { .. } => None,
        }
    }

    fn fill(&self, instrument: &Instrument, second: u64) -> Result<i64, Refusal> {
        quote_with(self.rows, self.view, second, instrument).map(|quote| quote.price_paise)
    }
}
