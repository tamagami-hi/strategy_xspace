use super::book::Sim;
use super::order::Order;
use super::record::{settlement_fill, trade_row};
use crate::archive::layout::MatrixKind;
use crate::clock::unix_second;
use crate::costs::charges::{Delivery, Settlement, charge_settlement};
use crate::results::fills::FillReason;
use crate::results::trades::OptionType;
use serde_json::json;
use time::Date;
use time::macros::{date, time};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyKind {
    Mean30Minutes,
    LastSpot,
}

impl ProxyKind {
    pub fn on(date: Date) -> Self {
        if (date!(2026 - 08 - 03)..date!(2026 - 12 - 07)).contains(&date) {
            Self::LastSpot
        } else {
            Self::Mean30Minutes
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Mean30Minutes => "mean_captured_spot_30m",
            Self::LastSpot => "last_captured_spot_at_fo_close",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProxySource {
    #[default]
    Chain,
    Matrix(MatrixKind),
}

impl ProxySource {
    fn name(self, underlying: &str) -> String {
        match self {
            Self::Chain => format!("INDICES/{underlying}/spot_price"),
            Self::Matrix(kind) => format!("{}/{underlying}/spot", kind.folder()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counted {
    Seconds,
    Minutes,
    Bars,
}

impl Counted {
    fn names(self) -> [&'static str; 3] {
        match self {
            Self::Seconds => ["captured_seconds", "expected_seconds", "gap_seconds"],
            Self::Minutes => ["captured_minutes", "expected_minutes", "gap_minutes"],
            Self::Bars => ["captured_bars", "expected_bars", "gap_bars"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpotProxy {
    pub date: Date,
    pub close_second: u64,
    pub kind: ProxyKind,
    pub first_second: u64,
    pub last_second: Option<u64>,
    pub captured: u32,
    pub expected: u32,
    pub counted: Counted,
    pub sum_paise: Option<i128>,
    pub price_paise: Option<i64>,
    pub unknown: Option<&'static str>,
    pub source: ProxySource,
}

impl SpotProxy {
    pub fn from_source(self, source: ProxySource) -> Self {
        Self { source, ..self }
    }

    pub(super) fn missing(date: Date, close_second: u64) -> Self {
        let kind = ProxyKind::on(date);
        Self {
            date,
            close_second,
            kind,
            first_second: if kind == ProxyKind::Mean30Minutes {
                unix_second(date, time!(15:00))
            } else {
                close_second
            },
            last_second: None,
            captured: 0,
            counted: Counted::Seconds,
            expected: if kind == ProxyKind::Mean30Minutes {
                1_800
            } else {
                0
            },
            sum_paise: None,
            price_paise: None,
            unknown: Some("no_settlement_spot"),
            source: ProxySource::Chain,
        }
    }
}

pub fn intrinsic(option_type: OptionType, strike_paise: i64, spot_paise: i64) -> Option<i64> {
    if spot_paise == 0 {
        return None;
    }
    let difference = match option_type {
        OptionType::Ce => i128::from(spot_paise) - i128::from(strike_paise),
        OptionType::Pe => i128::from(strike_paise) - i128::from(spot_paise),
    };
    i64::try_from(difference.max(0)).ok()
}

impl Sim<'_> {
    pub fn holds_expiring(&self) -> bool {
        let today = Some(self.context.date);
        self.open
            .iter()
            .any(|held| held.instrument.expiry() == today)
            || self
                .pending
                .iter()
                .any(|order| order.order.instrument.expiry() == today)
    }

    pub fn settle_expiry(&mut self, now: u64, proxy: &SpotProxy) -> usize {
        let context = self.context;
        if now < context.close_second
            || proxy.close_second != context.close_second
            || proxy.date != context.date
        {
            return 0;
        }
        let mut lapsed = Vec::new();
        let pending = std::mem::take(&mut self.pending);
        for waiting in pending {
            if waiting.order.instrument.expiry() != Some(context.date) {
                self.pending.push(waiting);
            } else if let Some(priced) = waiting
                .priced
                .filter(|priced| priced.second < context.close_second)
            {
                self.filled(waiting, priced);
            } else if waiting.opens {
                self.event(
                    context.close_second,
                    "entry_unfilled",
                    Some(&waiting.order),
                    json!({ "reason": "expiry" }),
                );
            } else if let Some((waiting, _)) = self.at_close(waiting) {
                lapsed.push(waiting.order.leg);
                self.event(
                    context.close_second,
                    "order_lapsed",
                    Some(&waiting.order),
                    json!({ "reason": "expiry" }),
                );
            }
        }
        let legs: Vec<_> = self
            .open
            .iter()
            .filter(|position| position.instrument.expiry() == Some(context.date))
            .map(|position| position.leg)
            .collect();
        for leg in &legs {
            let Some(index) = self.open.iter().position(|position| position.leg == *leg) else {
                continue;
            };
            let mut position = self.open.remove(index);
            let instrument = position.instrument.clone();
            let kind = instrument.kind();
            let option = instrument.option_details();
            let cash = proxy.price_paise.and_then(|spot| match option {
                Some((side, strike, _)) => intrinsic(side, strike, spot),
                None => Some(spot),
            });
            let delivery = match option {
                Some((side, ..)) => proxy.price_paise.zip(cash).and_then(|(spot, cash_paise)| {
                    Delivery::of(kind, side, position.side, spot, cash_paise)
                }),
                None => cash.and_then(|price| Delivery::of_future(kind, position.side, price)),
            };
            if cash.is_none() {
                self.cycle.spoiled = true;
                let waited = lapsed.iter().filter(|waited| *waited == leg);
                self.today.unfilled.extend(waited);
            }
            let charged = cash.map(|cash_paise| {
                charge_settlement(
                    &context.tables,
                    &Settlement {
                        date: context.date,
                        exchange: instrument.charged_on(context.exchange),
                        kind,
                        holder: position.side,
                        cash_paise,
                        quantity: position.quantity,
                        delivery,
                    },
                )
            });
            let charged_as = (instrument.charged_on(context.exchange), kind);
            match &charged {
                Some(charged) => self.book_charge(charged_as, charged),
                None => {
                    let unknown = proxy.unknown.unwrap_or("settlement_overflow");
                    self.book_unknown_charge(charged_as, unknown);
                }
            }
            let fill = cash.zip(charged.as_ref()).map(|(cash, charged)| {
                let fill = settlement_fill(
                    &context,
                    &position,
                    cash,
                    charged.components,
                    self.next_fill,
                );
                self.next_fill += 1;
                fill
            });
            if let Some(pnl) = cash.and_then(|cash| position.pnl_at(cash)) {
                position.mae = position.mae.min(pnl);
                position.mfe = position.mfe.max(pnl);
            }
            let trade = trade_row(
                &self.underlying,
                &position,
                fill.as_ref(),
                FillReason::Expiry,
                self.next_trade,
            );
            self.next_trade += 1;
            self.book_trade(trade);
            if let Some(fill) = fill {
                self.fills.push(fill);
            }
            let order = Order {
                leg: *leg,
                instrument,
                side: position.side.opposite(),
                lots: position.lots,
                lot: position.lot,
                reason: FillReason::Expiry,
                re_entry_count: position.re_entry_count,
                vix: position.vix_entry,
            };
            let [captured, expected, gap] = proxy.counted.names();
            let mut detail = json!({
                "approximate": true,
                "proxy": proxy.kind.name(),
                "source": proxy.source.name(&self.underlying),
                "window_start_second": proxy.first_second,
                "spot_paise": proxy.price_paise,
                "cash_paise": cash,
                captured: proxy.captured,
                expected: proxy.expected,
                gap: proxy.expected.saturating_sub(proxy.captured),
                "sum_paise": proxy.sum_paise.map(|sum| sum.to_string()),
                "last_captured_second": proxy.last_second,
                "age_seconds": proxy.last_second.map(|last| context.close_second.saturating_sub(last)),
                "unknown": proxy.unknown,
                "unknown_charges": charged.as_ref().map(|charged| &charged.unknown),
                "exercise_basis": delivery.map(|_| "delivery").or(option.map(|_| "intrinsic_value")),
            });
            if proxy.counted == Counted::Bars {
                detail["from_bar_closes"] = json!(true);
            }
            self.event(context.close_second, "settlement", Some(&order), detail);
        }
        legs.len()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/settle.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/settle_minutes.rs"]
mod minute_tests;
