use crate::archive::chain::columns::Side;
use crate::live::quotes::{Quote, Quotes};
use crate::whatif::here::Here;
use crate::whatif::highest::Seen;
use crate::whatif::known::Known;
use crate::whatif::peak::Reached;
use crate::whatif::price::Contract;
use crate::whatif::spot::MINUTE;
use crate::whatif::typed::Trade;

const PAISE: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Last {
    pub index: f64,
    pub second: u64,
    pub trade: Option<Trade>,
}

pub struct Market<'a> {
    pub here: Here<'a>,
    pub price: Option<i64>,
    pub traded: Option<i64>,
}

impl Last {
    pub fn of(quotes: &Quotes, known: &Known, legs: &[Contract]) -> Option<Self> {
        let second = quotes.second;
        let is_later = second > known.second() && second < known.hours().close;
        if quotes.expiry != known.day().expiry || !is_later {
            return None;
        }
        let is_young = |quote: &Quote| quote.heard.is_none_or(|heard| heard + MINUTE > second);
        let price = |leg: &Contract| {
            let strike = (leg.strike * PAISE).round() as i64;
            let mut strikes = quotes.strikes.iter();
            let (_, [call, put]) = strikes.find(|(listed, _)| *listed == strike)?;
            let quote = match leg.side {
                Side::Call => call,
                Side::Put => put,
            };
            quote.filter(is_young)?.last
        };
        Some(Self {
            index: quotes.index? as f64 / PAISE,
            second,
            trade: Trade::of(legs.iter().map(price)),
        })
    }
}

impl Seen {
    pub fn and(self, last: Last, half_past_nine: u64) -> Self {
        let least = self.highest.map_or(i64::MIN, |highest| highest.paise);
        let price = last.trade.map(|trade| trade.paise);
        let price = price.filter(|paise| *paise > least);
        let Some(paise) = price.filter(|_| last.second > half_past_nine) else {
            return self;
        };
        Self {
            highest: Some(Reached {
                paise,
                second: last.second,
            }),
            higher_before: self.higher_before.filter(|before| before.paise > paise),
            ..self
        }
    }
}

impl<'a> Here<'a> {
    pub fn at_the_market(
        self,
        legs: &[Contract],
        (trade, last): (Option<Trade>, Option<Last>),
    ) -> Market<'a> {
        let told = |its: Option<Self>, trade: Option<Trade>, ruled: Option<Self>| {
            let traded = trade.map(|trade| trade.paise);
            Some(Market {
                price: traded.filter(|_| its.is_some()),
                here: its.or(ruled)?,
                traded,
            })
        };
        let its = trade.and_then(|trade| self.traded_at(legs, trade).ok());
        let picture = told(its, trade, None);
        let from = picture.as_ref().map_or(&self, |market| &market.here);
        let now = last.and_then(|last| {
            let place = (last.index, last.second);
            let kept = from.standing_on(place, true).ok()?;
            let its = last
                .trade
                .and_then(|trade| kept.traded_at(legs, trade).ok());
            told(its, last.trade, from.standing_on(place, false).ok())
        });
        now.or(picture).unwrap_or(Market {
            here: self,
            price: None,
            traded: trade.map(|trade| trade.paise),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/at_the_market.rs"]
mod tests;
