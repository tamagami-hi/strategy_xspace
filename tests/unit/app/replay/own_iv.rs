use super::*;
use crate::replay::alert_market::book_delta;
use crate::replay::candle_lines::candle_iv_view;
use crate::replay::candle_series::candle_chain;
use crate::replay::day::Priced;
use crate::replay::futures::{Futures, NoFutures};
use crate::replay::iv::IvOf;
use crate::replay::manual::{Asked as Order, BookAsked, Manual};
use crate::replay::whatif::expiry_afternoon;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Column;
use ssp_core::archive::layout::Underlying;
use ssp_core::exchange::{Exchange, UnderlyingKind};
use ssp_core::market_table::minutes::Pricing;
use ssp_core::spec::document::CheckOn;
use ssp_core::tables::{InstrumentKind, LotSizeRow, RiskFreeRateRow, Segment, SessionRow};
use time::macros::{date, time};

const STRIKE: i64 = 2_500_000;
const LOT: i32 = 75;
const SAVED_IV: f64 = expiry_afternoon::SAVED_IV_PERCENT / 100.0;

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

fn rows(day: &Arc<CandleReplayDay>) -> ManualRows {
    ManualRows {
        underlying: "NIFTY".to_string(),
        kind: UnderlyingKind::Index,
        date: expiry_afternoon::DAY,
        exchange: Some(Exchange::Nse),
        sessions: vec![SessionRow {
            id: 0,
            exchange: Exchange::Nse,
            segment: Segment::Fo,
            open: time!(09:15),
            close: time!(15:30),
            expiring_index_close: None,
            effective_from: date!(2019 - 01 - 01),
            verified: false,
            on_date: None,
        }],
        holidays: Vec::new(),
        lot_sizes: vec![LotSizeRow {
            id: 1,
            underlying: "NIFTY".to_string(),
            instrument_kind: InstrumentKind::IndexOption,
            lot_size: LOT,
            first_expiry: date!(2019 - 01 - 01),
            verified: false,
        }],
        rates: vec![RiskFreeRateRow {
            id: 7,
            effective_from: date!(2019 - 01 - 01),
            rate_ppb: 60_000_000,
        }],
        charges: Vec::new(),
        futures: Futures::Missing(NoFutures::NoFile {
            folder: "INDICES_FnO",
            date: expiry_afternoon::DAY,
        }),
        pricing: OptionPricing::Candles(Arc::clone(day)),
        priced: Priced::of_candles(day),
        stand_ins: Vec::new(),
        no_lot: Vec::new(),
    }
}

fn straddle() -> [Instrument; 2] {
    [ChainSide::Call, ChainSide::Put].map(|side| Instrument {
        expiry: expiry_afternoon::DAY,
        contract: Contract::Option {
            side,
            strike_paise: STRIKE,
        },
    })
}

fn stop_delta(market: &DayMarket<'_, impl Holds>, instrument: &Instrument, second: u64) -> f64 {
    let asked = Asked {
        instrument,
        side: Side::Sell,
        check_on: CheckOn::Ltp,
        spot: false,
        delta: true,
        bullish: false,
    };
    market
        .walk(&asked, second)
        .close
        .unwrap()
        .beside
        .delta
        .unwrap()
}

fn line(day: &CandleReplayDay, of: IvOf, pricing: Pricing<'_>) -> Value {
    candle_iv_view(day, of, pricing)["value"][expiry_afternoon::MINUTE].clone()
}

fn afternoon() -> Arc<CandleReplayDay> {
    let candles = tempfile::tempdir().unwrap();
    expiry_afternoon::write(candles.path());
    let ltp = [Column::Price(PriceField::Ltp)];
    let date = expiry_afternoon::DAY;
    Arc::new(CandleReplayDay::open_index(candles.path(), nifty(), date, &ltp).unwrap())
}

fn one_lot_sold(instrument: Instrument) -> BookAsked {
    BookAsked::Place(Order {
        instrument,
        side: Side::Sell,
        lots: 1,
        second: None,
        key: None,
    })
}

#[test]
fn chain_line_payoff_stop_and_alert_tell_one_iv_and_one_delta_and_not_fyers() {
    let day = afternoon();
    let second = day.second(expiry_afternoon::MINUTE);
    let rows = rows(&day);
    let (rates, sessions) = (rows.rates.clone(), rows.sessions.clone());
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let mut manual = Manual::new(rows);
    let mut view = View::new(day.days());
    view.advance(second);
    let frames = day.seconds();
    for instrument in straddle() {
        let asked = one_lot_sold(instrument);
        manual.serve((&view, None), &frames, second, asked).unwrap();
    }
    let chain = candle_chain(&day, nifty(), second, pricing).unwrap();
    let at = |strike| day.strikes().binary_search(&strike).unwrap();
    let market = DayMarket {
        rows: manual.rows(),
        view: &view,
        quotes: None,
    };
    let sides = [ChainSide::Call, ChainSide::Put];
    let wanted = sides.map(|side| (side, STRIKE));
    let payoff = Market::of_candles(&day, second, &market.tables(), &wanted);
    let mut sold = 0.0;
    let mut ivs = Vec::new();
    for (side, instrument) in sides.into_iter().zip(straddle()) {
        let name = ["ce", "pe"][usize::from(side == ChainSide::Put)];
        let shown = &chain["strikes"][at(STRIKE)][name];
        let (iv, delta) = (
            shown["iv"].as_f64().unwrap(),
            shown["delta"].as_f64().unwrap(),
        );
        assert!(iv > 2.5 * SAVED_IV, "{iv}");
        assert_eq!(payoff.iv(side, STRIKE), Ok(iv));
        let option = IvOf::Option {
            side,
            strike: STRIKE,
        };
        assert_eq!(
            line(&day, option, pricing),
            json!((iv * 10_000.0).round() as i64)
        );
        let stop = stop_delta(&market, &instrument, second);
        assert!((stop - delta).abs() < 1e-12, "{stop} {delta}");
        sold -= delta * f64::from(LOT);
        ivs.push(iv);
    }
    let at_the_money = (ivs[0] + ivs[1]) / 2.0;
    assert_eq!(payoff.atm_iv, Ok(at_the_money));
    assert_eq!(
        line(&day, IvOf::Atm, pricing),
        json!((at_the_money * 10_000.0).round() as i64)
    );
    let deep = IvOf::Option {
        side: ChainSide::Call,
        strike: expiry_afternoon::DEEP,
    };
    let shown = &chain["strikes"][at(expiry_afternoon::DEEP)]["ce"];
    assert_eq!(shown["iv_other_side"], true);
    let iv = shown["iv"].as_f64().unwrap();
    assert_eq!(
        line(&day, deep, pricing),
        json!((iv * 10_000.0).round() as i64)
    );
    let alert = book_delta(&manual, None, second).unwrap();
    assert!((alert - sold).abs() < 1e-9, "{alert} {sold}");
}

#[test]
fn a_stop_and_an_alert_on_an_iv_of_the_other_side_read_the_delta_the_chain_shows() {
    let day = afternoon();
    let second = day.second(expiry_afternoon::MINUTE);
    let rows = rows(&day);
    let (rates, sessions) = (rows.rates.clone(), rows.sessions.clone());
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let chain = candle_chain(&day, nifty(), second, pricing).unwrap();
    let shown = |strike| {
        let at = day.strikes().binary_search(&strike).unwrap();
        chain["strikes"][at]["ce"].clone()
    };
    let deep = shown(expiry_afternoon::DEEP);
    assert_eq!(deep["iv_other_side"], true);
    let delta = deep["delta"].as_f64().unwrap();
    let instrument = Instrument {
        expiry: expiry_afternoon::DAY,
        contract: Contract::Option {
            side: ChainSide::Call,
            strike_paise: expiry_afternoon::DEEP,
        },
    };
    let mut manual = Manual::new(rows);
    let mut view = View::new(day.days());
    view.advance(second);
    let asked = one_lot_sold(instrument);
    let frames = day.seconds();
    manual.serve((&view, None), &frames, second, asked).unwrap();
    let market = DayMarket {
        rows: manual.rows(),
        view: &view,
        quotes: None,
    };
    let stop = stop_delta(&market, &instrument, second);
    assert!((stop - delta).abs() < 1e-12, "{stop} {delta}");
    let alert = book_delta(&manual, None, second).unwrap();
    assert!((alert + delta * f64::from(LOT)).abs() < 1e-9, "{alert}");
    let quiet = shown(expiry_afternoon::QUIET);
    assert_eq!(
        (&quiet["iv"], &quiet["ltp_paise"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(quiet["greeks_unknown"], "no_quote");
}
