use crate::replay::book::side_name;
use crate::replay::grid::MILLIS;
use crate::replay::payoff::{Figures, PayoffBook, Priced, horizon, positions, priced, today};
use crate::replay::payoff_market::{Cause, Market, Tables};
use serde_json::{Value, json};
use ssp_core::payoff::{Extreme, Lognormal, Payoff, pop, risk_reward, spot_range};
use std::collections::BTreeSet;
use time::Date;

const PAISE: f64 = 100.0;
const NO_LEGS: &str = "the book holds no leg placed by the second";
const NO_SPOT: &str = "the spot is unknown at the second";
const OTHER_EXPIRY: &str = "the chain at the second has no ATM IV for the horizon's expiry";
const LATER: &str = "placed after the second";
const EXPIRY_WORDS: &str = "each included leg's value at the horizon expiry, less its entry, \
     times its signed quantity, plus the profit its exits realised by the second; \
     a future that expires later is carried to the horizon at the repo rate";
const TODAY_WORDS: &str = "each open option by Black-76 at its own implied volatility at the \
     second, with the forward moved in proportion to the spot and time run to its expiry \
     session's close; each future at its price at the second, moved in proportion to the spot";
const GREEKS_WORDS: &str = "Black-76 per unit times the signed quantity: delta per rupee of \
     the forward, gamma per rupee, theta in rupees per calendar day and vega in rupees per \
     volatility point; a future's delta is its signed quantity";
const POP_WORDS: &str = "the chance, under a risk-neutral lognormal spot at the horizon expiry \
     with the forward and that expiry's ATM IV, that the expiry payoff is above zero, \
     summed exactly over the payoff's profitable intervals between its breakevens";

fn paise(rupees: f64) -> i64 {
    (rupees * PAISE).round() as i64
}

fn cause_view(cause: &Cause) -> Value {
    json!({"code": cause.code, "words": cause.words})
}

fn figures_view(figures: &Figures) -> Value {
    json!({
        "delta": figures.delta,
        "gamma": figures.gamma,
        "theta": figures.theta,
        "vega": figures.vega,
    })
}

fn leg_view(one: &Priced<'_>) -> Value {
    let leg = &one.held.leg;
    let instrument = &leg.instrument;
    let iv = one.iv.as_ref().and_then(|iv| iv.as_ref().ok().copied());
    json!({
        "leg": leg.id,
        "kind": instrument.kind(),
        "strike_paise": instrument.strike_paise(),
        "expiry": instrument.expiry.to_string(),
        "side": side_name(leg.side),
        "open_lots": one.open_lots,
        "quantity": one.units as i64,
        "entry_paise": leg.entry_paise,
        "realised_paise": one.realised,
        "iv": iv,
        "iv_other_side": one.iv_other_side,
        "greeks": one.greeks.as_ref().ok().map(figures_view),
        "unknown": one.greeks.as_ref().err().map(cause_view),
    })
}

fn extreme_paise(extreme: Extreme) -> (Value, bool) {
    match extreme {
        Extreme::Bounded(value) => (json!(paise(value)), false),
        Extreme::Unbounded => (Value::Null, true),
    }
}

fn basis_view(market: &Market) -> Value {
    json!({
        "forward_paise": market.forward.as_ref().ok().map(|forward| forward * PAISE),
        "forward_from": market.forward_source,
        "atm_iv": market.atm_iv.as_ref().ok(),
        "rate": market.rate.as_ref().ok().map(|rate| rate.value),
        "risk_free_rate_id": market.rate.as_ref().ok().map(|rate| rate.row),
        "years": market.years.as_ref().ok(),
        "iv_from": market.iv_source,
        "expiry": EXPIRY_WORDS,
        "t0": TODAY_WORDS,
        "greeks": GREEKS_WORDS,
        "pop": POP_WORDS,
    })
}

struct Curve {
    spots: Option<Vec<f64>>,
    t0: Result<Vec<f64>, Vec<Value>>,
}

fn curve(priced: &[Priced<'_>], market: &Market, booked: f64) -> Curve {
    let Some(spot) = market.spot else {
        let why = json!({"leg": null, "code": "no_spot", "words": NO_SPOT});
        return Curve {
            spots: None,
            t0: Err(vec![why]),
        };
    };
    let spots = spot_range(spot);
    let mut unknown = Vec::new();
    let mut t0 = vec![booked; spots.len()];
    for one in priced {
        for (at, spot) in spots.iter().enumerate() {
            match today(one, market, *spot) {
                Ok(value) => t0[at] += value,
                Err(why) => {
                    let mut seen = cause_view(&why);
                    seen["leg"] = json!(one.held.leg.id);
                    unknown.push(seen);
                    break;
                }
            }
        }
    }
    Curve {
        spots: Some(spots),
        t0: if unknown.is_empty() {
            Ok(t0)
        } else {
            Err(unknown)
        },
    }
}

fn pop_of(payoff: &Payoff, market: &Market, horizon: Date) -> Result<f64, Cause> {
    if market.expiry != Some(horizon) {
        return Err(Cause::new("other_expiry", OTHER_EXPIRY));
    }
    let lognormal = Lognormal {
        forward: market.forward.clone()?,
        sigma: market.atm_iv.clone()?,
        years: market.years.clone()?,
    };
    Ok(pop(payoff, &lognormal))
}

fn paise_all(values: &[f64]) -> Vec<i64> {
    values.iter().map(|value| paise(*value)).collect()
}

pub fn payoff_view(
    book: &PayoffBook,
    include: Option<&BTreeSet<u16>>,
    market: &Market,
    tables: &Tables<'_>,
) -> Value {
    let wanted = |id: u16| include.is_none_or(|ids| ids.contains(&id));
    let chosen = book.legs.iter().filter(|held| wanted(held.leg.id));
    let (placed, later): (Vec<_>, Vec<_>) =
        chosen.partition(|held| held.leg.entry_second <= book.second);
    let priced: Vec<Priced<'_>> = placed
        .iter()
        .map(|held| priced(held, book.second, market))
        .collect();
    let left_out: Vec<Value> = later
        .iter()
        .map(|held| json!({"leg": held.leg.id, "why": LATER}))
        .collect();
    let total = Figures::total(priced.iter().map(|one| one.greeks.as_ref().ok().copied()));
    let greeks_unknown: Vec<Value> = priced
        .iter()
        .filter_map(|one| {
            let why = one.greeks.as_ref().err()?;
            let mut seen = cause_view(why);
            seen["leg"] = json!(one.held.leg.id);
            Some(seen)
        })
        .collect();
    let mut realised = priced.iter().map(|one| one.realised);
    let booked = realised.try_fold(0_i64, |sum, one| sum.checked_add(one?));
    let mut answer = json!({
        "ts": book.second * MILLIS,
        "priced_ts": market.ts_ms,
        "legs": priced.iter().map(leg_view).collect::<Vec<Value>>(),
        "left_out": left_out,
        "greeks": total.as_ref().map(figures_view),
        "greeks_unknown": greeks_unknown,
        "booked_paise": booked,
        "basis": basis_view(market),
        "horizon": null,
        "spot_paise": null,
        "expiry_pnl_paise": null,
        "t0_pnl_paise": null,
        "t0_unknown": [],
        "breakevens_paise": null,
        "max_profit_paise": null,
        "max_profit_unbounded": null,
        "max_loss_paise": null,
        "max_loss_unbounded": null,
        "risk_reward": null,
        "pop": null,
        "pop_unknown": null,
        "unknown": null,
    });
    let Some(horizon) = horizon(&priced) else {
        answer["unknown"] = cause_view(&Cause::new("no_legs", NO_LEGS));
        return answer;
    };
    answer["horizon"] = json!(horizon.to_string());
    let booked = booked.unwrap_or_default() as f64 / PAISE;
    let curve = curve(&priced, market, booked);
    answer["spot_paise"] = json!(curve.spots.as_deref().map(paise_all));
    match curve.t0 {
        Ok(t0) => answer["t0_pnl_paise"] = json!(paise_all(&t0)),
        Err(unknown) => answer["t0_unknown"] = json!(unknown),
    }
    let positions = match positions(&priced, horizon, tables) {
        Ok(positions) => positions,
        Err(why) => {
            answer["unknown"] = cause_view(&why);
            return answer;
        }
    };
    let payoff = Payoff { positions, booked };
    if let Some(spots) = &curve.spots {
        let expiry: Vec<f64> = spots.iter().map(|spot| payoff.at_expiry(*spot)).collect();
        answer["expiry_pnl_paise"] = json!(paise_all(&expiry));
    }
    answer["breakevens_paise"] = json!(paise_all(&payoff.breakevens()));
    let (profit, loss) = (payoff.max_profit(), payoff.max_loss());
    (answer["max_profit_paise"], answer["max_profit_unbounded"]) = {
        let (value, open) = extreme_paise(profit);
        (value, json!(open))
    };
    (answer["max_loss_paise"], answer["max_loss_unbounded"]) = {
        let (value, open) = extreme_paise(loss);
        (value, json!(open))
    };
    answer["risk_reward"] = json!(risk_reward(profit, loss));
    match pop_of(&payoff, market, horizon) {
        Ok(chance) => answer["pop"] = json!(chance),
        Err(why) => answer["pop_unknown"] = cause_view(&why),
    }
    answer
}
