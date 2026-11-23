use crate::cli::LegArg;
use serde::Serialize;
use ssp_core::margin::book::{Book, netted};
use ssp_core::margin::requirement::{Tier, Uncharged, elm, span_parts, tiers};
use ssp_core::span::elm::ElmDay;
use ssp_core::span::table::{Commodity, Contract, SCENARIOS, SpanTable};
use std::collections::BTreeMap;
use time::Date;

const PAISE_OF_A_RUPEE: i128 = 100;
const PPM_OF_A_PERCENT: i64 = 10_000;
const MICRO: i64 = 1_000_000;
const EXPIRING: &str = "the contracts expiring on the day";
const REST: &str = "the contracts not expiring on the day";
const MOVES: [&str; SCENARIOS] = [
    "price unchanged, volatility up",
    "price unchanged, volatility down",
    "price up a third, volatility up",
    "price up a third, volatility down",
    "price down a third, volatility up",
    "price down a third, volatility down",
    "price up two thirds, volatility up",
    "price up two thirds, volatility down",
    "price down two thirds, volatility up",
    "price down two thirds, volatility down",
    "price up the whole range, volatility up",
    "price up the whole range, volatility down",
    "price down the whole range, volatility up",
    "price down the whole range, volatility down",
    "price up twice the range, 35% of the loss",
    "price down twice the range, 35% of the loss",
];

#[derive(Debug, Serialize)]
pub(crate) struct BookReport {
    pub(crate) file: String,
    pub(crate) underlying: String,
    pub(crate) underlying_price: Option<String>,
    pub(crate) legs: Vec<LegReport>,
    pub(crate) tiers: Vec<TierReport>,
    pub(crate) scan: Option<String>,
    pub(crate) calendar: Option<String>,
    pub(crate) net_option_value: Option<String>,
    pub(crate) span: Option<String>,
    pub(crate) elm: Option<String>,
    pub(crate) span_and_elm: Option<String>,
    pub(crate) refused: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct LegReport {
    contract: String,
    units: i64,
    price: Option<String>,
    composite_delta: Option<f64>,
    elm_percent: Option<f64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct TierReport {
    contracts: &'static str,
    worst_scenario: usize,
    worst_loss: String,
    scenarios: Vec<String>,
}

fn rupees(paise: i128) -> String {
    let sign = if paise < 0 { "-" } else { "" };
    let (whole, part) = (
        paise.abs() / PAISE_OF_A_RUPEE,
        paise.abs() % PAISE_OF_A_RUPEE,
    );
    format!("{sign}{whole}.{part:02}")
}

fn money(paise: i64) -> String {
    rupees(i128::from(paise))
}

pub(crate) fn book_reports(
    file: &str,
    date: Date,
    table: &SpanTable,
    legs: &[LegArg],
    rates: Option<&ElmDay>,
) -> Vec<BookReport> {
    let mut books: BTreeMap<&str, Vec<(Contract, i64)>> = BTreeMap::new();
    for leg in legs {
        let held = books.entry(&leg.underlying).or_default();
        held.push((leg.contract, leg.units));
    }
    books
        .into_iter()
        .map(|(underlying, legs)| {
            let book = netted(legs);
            let mut report = blank(file, underlying);
            match table.commodities.get(underlying) {
                Some(commodity) => worked(&mut report, commodity, &book, date, rates),
                None => report.refused = Some(format!("{underlying} is not in {file}")),
            }
            report
        })
        .collect()
}

fn blank(file: &str, underlying: &str) -> BookReport {
    BookReport {
        file: file.to_string(),
        underlying: underlying.to_string(),
        underlying_price: None,
        legs: Vec::new(),
        tiers: Vec::new(),
        scan: None,
        calendar: None,
        net_option_value: None,
        span: None,
        elm: None,
        span_and_elm: None,
        refused: None,
    }
}

fn refusal(report: &BookReport, uncharged: Uncharged) -> String {
    let (underlying, file) = (&report.underlying, &report.file);
    match uncharged {
        Uncharged::Missing(contract) => {
            format!("{} is not in {file}", contract.spelled(underlying))
        }
        Uncharged::NoRate(contract) => {
            format!("{} has no ELM rate", contract.spelled(underlying))
        }
        Uncharged::TooLarge => format!("{underlying}'s margin is past what paise hold"),
    }
}

fn worked(
    report: &mut BookReport,
    commodity: &Commodity,
    book: &Book,
    date: Date,
    rates: Option<&ElmDay>,
) {
    report.underlying_price = Some(money(commodity.price));
    report.legs = leg_reports(&report.underlying, commodity, book, rates);
    let charged = span_parts(commodity, book, date)
        .and_then(|parts| Ok((parts, parts.margin().ok_or(Uncharged::TooLarge)?)))
        .and_then(|found| Ok((found, tiers(commodity, book, date)?)));
    let ((parts, span), tiers) = match charged {
        Ok(charged) => charged,
        Err(uncharged) => {
            report.refused = Some(refusal(report, uncharged));
            return;
        }
    };
    report.tiers = tiers
        .iter()
        .map(|tier| tier_report(&report.underlying, commodity, book, date, tier))
        .collect();
    report.scan = Some(money(parts.scan));
    report.calendar = Some(money(parts.calendar));
    report.net_option_value = Some(money(parts.nov));
    report.span = Some(money(span));
    let rate = |contract: &Contract| rates?.rate_ppm(&report.underlying, contract);
    match elm(commodity, book, rate) {
        Ok(exposure) => {
            report.elm = Some(money(exposure));
            report.span_and_elm = Some(rupees(i128::from(span) + i128::from(exposure)));
        }
        Err(uncharged) => report.refused = Some(refusal(report, uncharged)),
    }
}

fn leg_reports(
    underlying: &str,
    commodity: &Commodity,
    book: &Book,
    rates: Option<&ElmDay>,
) -> Vec<LegReport> {
    book.iter()
        .map(|(contract, units)| {
            let risk = commodity.risk(contract);
            let rate = rates.and_then(|rates| rates.rate_ppm(underlying, contract));
            LegReport {
                contract: contract.spelled(underlying),
                units: *units,
                price: risk.map(|risk| money(risk.price)),
                composite_delta: risk.map(|risk| risk.delta_micro as f64 / MICRO as f64),
                elm_percent: rate.map(|rate| rate as f64 / PPM_OF_A_PERCENT as f64),
            }
        })
        .collect()
}

fn tier_report(
    underlying: &str,
    commodity: &Commodity,
    book: &Book,
    date: Date,
    tier: &Tier,
) -> TierReport {
    let held: Vec<(&Contract, &i64)> = book
        .iter()
        .filter(|(contract, _)| (contract.expiry() == date) == tier.expiring)
        .collect();
    let worst = tier.worst();
    let place = tier.losses.iter().position(|loss| *loss == worst);
    let mut lines = vec![line(
        "scenario",
        "what moves",
        held.iter()
            .map(|(c, q)| format!("{} x {q}", c.spelled(underlying))),
        "the book's loss",
    )];
    for (scenario, loss) in tier.losses.iter().enumerate() {
        let each = held.iter().map(|(contract, units)| {
            let risk = commodity.risk(contract);
            let lost = risk.map(|risk| i128::from(**units) * i128::from(risk.losses[scenario]));
            lost.map_or_else(String::new, rupees)
        });
        let number = (scenario + 1).to_string();
        lines.push(line(&number, MOVES[scenario], each, &money(*loss)));
    }
    TierReport {
        contracts: if tier.expiring { EXPIRING } else { REST },
        worst_scenario: place.map_or(0, |place| place + 1),
        worst_loss: money(worst),
        scenarios: lines,
    }
}

fn line(scenario: &str, moves: &str, legs: impl Iterator<Item = String>, loss: &str) -> String {
    let legs: String = legs.map(|leg| format!("  {leg:>30}")).collect();
    format!("{scenario:>8}  {moves:<44}{legs}  {loss:>16}")
}
