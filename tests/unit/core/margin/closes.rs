use super::hours;
use crate::archive::chain::columns::Side as ChainSide;
use crate::archive::layout::MatrixKind;
use crate::backtest::session::window;
use crate::backtest::support::edited;
use crate::clock::unix_second;
use crate::exchange::{Exchange, UnderlyingKind};
use crate::exposure::day::{Market, window_of};
use crate::exposure::holding::{Contract as Held, Holding};
use crate::greeks::expiry_instant_ms;
use crate::margin::position::Position;
use crate::results::trades::OptionType;
use crate::span::table::Contract;
use crate::spec::document::Document;
use crate::tables::{InstrumentKind, Segment, SessionRow, session_in_force};
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const EXPIRY_DAY: Date = date!(2026 - 12 - 08);
const NEXT_WEEK: Date = date!(2026 - 12 - 15);
const BEFORE_THE_CHANGE: Date = date!(2026 - 11 - 24);

fn row(id: i64, segment: Segment, close: Time, expiring: Option<Time>, from: Date) -> SessionRow {
    SessionRow {
        id,
        exchange: Exchange::Nse,
        segment,
        open: time!(09:15),
        close,
        expiring_index_close: expiring,
        effective_from: from,
        verified: false,
        on_date: None,
    }
}

fn seeded() -> Vec<SessionRow> {
    vec![
        row(2, Segment::Fo, time!(15:40), None, date!(2026 - 08 - 03)),
        row(
            3,
            Segment::Fo,
            time!(15:45),
            Some(time!(15:30)),
            date!(2026 - 12 - 07),
        ),
        row(8, Segment::Cm, time!(15:15), None, date!(2026 - 08 - 03)),
        row(9, Segment::Cm, time!(15:30), None, date!(2026 - 12 - 07)),
    ]
}

#[derive(Clone, Copy)]
enum Leg {
    IndexOption(Date),
    IndexFuture(Date),
    StockFuture(Date),
    Equity,
}

impl Leg {
    fn stock(self) -> bool {
        matches!(self, Leg::StockFuture(_) | Leg::Equity)
    }

    fn expiry(self) -> Option<Date> {
        match self {
            Leg::IndexOption(expiry) | Leg::IndexFuture(expiry) | Leg::StockFuture(expiry) => {
                Some(expiry)
            }
            Leg::Equity => None,
        }
    }

    fn json(self) -> Value {
        match self {
            Leg::IndexOption(_) => json!({ "type": "option", "side": "CE" }),
            Leg::IndexFuture(_) | Leg::StockFuture(_) => {
                json!({ "type": "future", "slot": "current" })
            }
            Leg::Equity => json!({ "type": "equity" }),
        }
    }

    fn holding(self, trade: u32) -> Holding {
        let symbol = match self.stock() {
            true => "M&M",
            false => "NIFTY",
        };
        let contract = match self {
            Leg::IndexOption(expiry) => Held::Option {
                side: ChainSide::Call,
                strike: 2_600_000,
                expiry,
            },
            leg => Held::Quoted {
                kind: match leg.stock() {
                    true => MatrixKind::Stocks,
                    false => MatrixKind::IndexFno,
                },
                symbol: symbol.to_string(),
                expiry: leg.expiry(),
            },
        };
        Holding {
            trade,
            signed_quantity: -65.0,
            kind: match self.stock() {
                true => UnderlyingKind::Stock,
                false => UnderlyingKind::Index,
            },
            contract,
            entry_second: unix_second(date!(2026 - 12 - 04), time!(09:20)),
            entry_date: date!(2026 - 12 - 04),
            entry_price: 10_000,
            entry_fill: trade,
            exit: None,
            until: self.expiry(),
        }
    }

    fn position(self, trade: u32) -> Position {
        let holding = self.holding(trade);
        Position {
            trade,
            underlying: match self.stock() {
                true => "M&M".to_string(),
                false => "NIFTY".to_string(),
            },
            kind: match self.stock() {
                true => UnderlyingKind::Stock,
                false => UnderlyingKind::Index,
            },
            contract: match self {
                Leg::IndexOption(expiry) => Some(Contract::Option {
                    expiry,
                    side: OptionType::Ce,
                    strike: 2_600_000,
                }),
                leg => leg.expiry().map(|expiry| Contract::Future { expiry }),
            },
            quantity: -65,
            entry_second: holding.entry_second,
            entry_date: holding.entry_date,
            entry_price: holding.entry_price,
            leaving: None,
        }
    }
}

fn document(legs: &[Leg]) -> Document {
    edited(|doc| {
        if legs[0].stock() {
            doc["underlying"] = json!({ "type": "stock", "symbol": "M&M" });
        }
        let template = doc["legs"][0].clone();
        doc["legs"] = legs
            .iter()
            .enumerate()
            .map(|(index, leg)| {
                let mut each = template.clone();
                each["id"] = json!(format!("leg{index}"));
                each["instrument"] = leg.json();
                if !matches!(leg, Leg::IndexOption(_)) {
                    each["strike"] = Value::Null;
                }
                each["risk"]["stop_loss"] = Value::Null;
                each["risk"]["target"] = Value::Null;
                each["reentry"] = Value::Null;
                each
            })
            .collect();
        doc["overall_risk"] = Value::Null;
        doc["filters"]["dte"] = Value::Null;
    })
}

fn nearest(legs: &[Leg]) -> Option<Date> {
    legs.iter().filter_map(|leg| leg.expiry()).min()
}

fn backtest_close(legs: &[Leg], sessions: &[SessionRow], date: Date) -> Time {
    let document = document(legs);
    let kind = crate::backtest::matrix::session_kind(&document).unwrap();
    let closing = nearest(legs).filter(|expiry| *expiry == date);
    window(sessions, &document, Exchange::Nse, date, kind, closing)
        .unwrap()
        .close_time
}

fn exposure_close(legs: &[Leg], sessions: &[SessionRow], date: Date) -> u64 {
    let holdings: Vec<Holding> = (1..).zip(legs).map(|(id, leg)| leg.holding(id)).collect();
    let held: Vec<&Holding> = holdings.iter().collect();
    let market = Market {
        exchange: Exchange::Nse,
        rates: &[],
        sessions,
        step_seconds: 60,
        time: None,
    };
    window_of(&market, &held, date).unwrap().close
}

fn margin_close(leg: Leg, sessions: &[SessionRow], date: Date) -> u64 {
    let row = session_in_force(sessions, Exchange::Nse, Segment::Fo, date).unwrap();
    let position = leg.position(1);
    hours(row, date, &position).close
}

#[test]
fn every_reader_closes_an_instrument_s_day_at_the_same_second() {
    let sessions = seeded();
    let cases: [(&[Leg], Date, Time); 7] = [
        (&[Leg::IndexOption(EXPIRY_DAY)], EXPIRY_DAY, time!(15:30)),
        (&[Leg::IndexOption(NEXT_WEEK)], EXPIRY_DAY, time!(15:45)),
        (&[Leg::IndexFuture(EXPIRY_DAY)], EXPIRY_DAY, time!(15:30)),
        (&[Leg::StockFuture(EXPIRY_DAY)], EXPIRY_DAY, time!(15:45)),
        (&[Leg::Equity], EXPIRY_DAY, time!(15:30)),
        (
            &[Leg::StockFuture(EXPIRY_DAY), Leg::Equity],
            EXPIRY_DAY,
            time!(15:30),
        ),
        (
            &[Leg::StockFuture(NEXT_WEEK), Leg::Equity],
            BEFORE_THE_CHANGE,
            time!(15:15),
        ),
    ];
    for (legs, date, close) in cases {
        let second = unix_second(date, close);
        let found = (
            backtest_close(legs, &sessions, date),
            exposure_close(legs, &sessions, date),
        );
        assert_eq!(found, (close, second), "{date} {:?}", legs.len());
    }
}

#[test]
fn margin_ends_an_expiring_position_at_its_instrument_s_close() {
    let sessions = seeded();
    for (leg, close) in [
        (Leg::IndexOption(EXPIRY_DAY), time!(15:30)),
        (Leg::IndexFuture(EXPIRY_DAY), time!(15:30)),
        (Leg::StockFuture(EXPIRY_DAY), time!(15:45)),
    ] {
        assert_eq!(
            margin_close(leg, &sessions, EXPIRY_DAY),
            unix_second(EXPIRY_DAY, close)
        );
    }
}

#[test]
fn an_index_option_expires_at_the_expiring_close_and_before_the_change_at_the_close() {
    let sessions = seeded();
    let ms = |date: Date, at: Time| Some(unix_second(date, at) * 1000);
    assert_eq!(
        expiry_instant_ms(EXPIRY_DAY, Exchange::Nse, &sessions),
        ms(EXPIRY_DAY, time!(15:30))
    );
    assert_eq!(
        expiry_instant_ms(BEFORE_THE_CHANGE, Exchange::Nse, &sessions),
        ms(BEFORE_THE_CHANGE, time!(15:40))
    );
}

#[test]
fn only_an_index_derivative_on_its_own_expiry_day_takes_the_expiring_close() {
    let fo = row(
        3,
        Segment::Fo,
        time!(15:45),
        Some(time!(15:30)),
        date!(2026 - 12 - 07),
    );
    let close = |kind, expiry| fo.close_for(kind, expiry, EXPIRY_DAY);
    assert_eq!(
        close(InstrumentKind::IndexOption, Some(EXPIRY_DAY)),
        time!(15:30)
    );
    assert_eq!(
        close(InstrumentKind::IndexFuture, Some(EXPIRY_DAY)),
        time!(15:30)
    );
    assert_eq!(
        close(InstrumentKind::IndexOption, Some(NEXT_WEEK)),
        time!(15:45)
    );
    assert_eq!(
        close(InstrumentKind::StockFuture, Some(EXPIRY_DAY)),
        time!(15:45)
    );
    assert_eq!(close(InstrumentKind::Equity, None), time!(15:45));
    let before = row(2, Segment::Fo, time!(15:40), None, date!(2026 - 08 - 03));
    assert_eq!(
        before.close_for(InstrumentKind::IndexOption, Some(EXPIRY_DAY), EXPIRY_DAY),
        time!(15:40)
    );
}
