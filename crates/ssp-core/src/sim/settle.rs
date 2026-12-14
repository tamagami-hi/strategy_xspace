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

const MINUTES_EXPECTED: u32 = 30;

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

pub fn spot_proxy(
    date: Date,
    open: u64,
    close: u64,
    now: u64,
    samples: impl IntoIterator<Item = (u64, Option<i64>)>,
) -> Option<SpotProxy> {
    if now < close {
        return None;
    }
    let kind = ProxyKind::on(date);
    let (first, after, expected) = match kind {
        ProxyKind::Mean30Minutes => (
            unix_second(date, time!(15:00)),
            unix_second(date, time!(15:30)),
            1_800,
        ),
        ProxyKind::LastSpot => (
            open,
            close.saturating_add(1),
            u32::try_from(close.checked_sub(open)?.checked_add(1)?).ok()?,
        ),
    };
    let window = samples
        .into_iter()
        .filter(|(second, _)| *second >= first && *second < after && *second <= close);
    let counted = Counted::Seconds;
    Some(averaged(
        (date, close, kind),
        (first, expected, counted),
        window,
    ))
}

pub fn minute_proxy(
    date: Date,
    (open, close, now): (u64, u64, u64),
    frames: impl IntoIterator<Item = (u64, Option<i64>)>,
    (closes, counted): (impl Fn(u64) -> bool, Counted),
) -> Option<SpotProxy> {
    let kind = ProxyKind::on(date);
    if kind == ProxyKind::LastSpot {
        return spot_proxy(date, open, close, now, frames);
    }
    if now < close {
        return None;
    }
    let first = unix_second(date, time!(15:00));
    let last = unix_second(date, time!(15:30));
    let held = |second: &u64| *second > first && *second <= last && *second <= close;
    let expected = match counted {
        Counted::Bars => (first..=last).filter(held).filter(|s| closes(*s)).count() as u32,
        _ => MINUTES_EXPECTED,
    };
    let window = frames
        .into_iter()
        .filter(|(second, _)| held(second) && closes(*second));
    Some(averaged(
        (date, close, kind),
        (first, expected, counted),
        window,
    ))
}

fn averaged(
    (date, close, kind): (Date, u64, ProxyKind),
    (first, expected, counted): (u64, u32, Counted),
    window: impl Iterator<Item = (u64, Option<i64>)>,
) -> SpotProxy {
    let mut captured = 0;
    let mut sum = Some(0i128);
    let mut last: Option<(u64, i64)> = None;
    for (second, price) in window {
        let Some(price) = price.filter(|price| *price != 0) else {
            continue;
        };
        captured += 1;
        sum = sum.and_then(|sum| sum.checked_add(i128::from(price)));
        if last.is_none_or(|(previous, _)| second > previous) {
            last = Some((second, price));
        }
    }
    let (price, unknown) = match (kind, captured, sum) {
        (_, 0, _) => (None, Some("no_settlement_spot")),
        (ProxyKind::LastSpot, _, _) => (last.map(|(_, price)| price), None),
        (ProxyKind::Mean30Minutes, _, Some(sum)) => {
            let divisor = i128::from(captured);
            let whole = sum / divisor;
            let remainder = sum % divisor;
            let rounded = if remainder.abs() >= (divisor + 1) / 2 {
                whole.checked_add(sum.signum())
            } else {
                Some(whole)
            };
            match rounded.and_then(|price| i64::try_from(price).ok()) {
                Some(price) => (Some(price), None),
                None => (None, Some("settlement_overflow")),
            }
        }
        (ProxyKind::Mean30Minutes, _, None) => (None, Some("settlement_overflow")),
    };
    SpotProxy {
        date,
        close_second: close,
        kind,
        first_second: first,
        last_second: last.map(|(second, _)| second),
        captured,
        expected,
        counted,
        sum_paise: sum.filter(|_| captured > 0),
        price_paise: price,
        unknown,
        source: ProxySource::Chain,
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
        let pending = std::mem::take(&mut self.pending);
        for waiting in pending {
            if waiting.order.instrument.expiry() != Some(context.date) {
                self.pending.push(waiting);
            } else if let Some(priced) = waiting
                .priced
                .filter(|priced| priced.second < context.close_second)
            {
                self.filled(waiting, priced);
            } else {
                let kind = if waiting.opens {
                    "entry_unfilled"
                } else {
                    "order_lapsed"
                };
                self.event(
                    context.close_second,
                    kind,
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
            self.book_charge(
                (instrument.charged_on(context.exchange), kind),
                charged.as_ref(),
                proxy.unknown.unwrap_or("settlement_overflow"),
            );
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
