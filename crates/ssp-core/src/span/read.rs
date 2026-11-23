use super::commodities::{Commodities, Defined};
use super::name::{SpanName, compact_date, compact_moment};
use super::portfolios::{Drafted, Portfolios};
use super::refusal::{Refusal, bad_value, not_modelled};
use super::table::{Commodity, Contract, Risk, SpanTable};
use super::tag::Tag;
use super::xml::{Elements, stream};
use std::collections::BTreeMap;
use std::io::BufRead;
use time::{Date, PrimitiveDateTime};

const FILE: &str = "the file";
const FORMAT: &str = "4.00";
const SETTLEMENT: &str = "1";
const NOT_SETTLEMENT: &str = "0";

#[derive(Default)]
struct Whole {
    format: Option<String>,
    created: Option<PrimitiveDateTime>,
    date: Option<Date>,
    settlement: Option<String>,
    portfolios: Portfolios,
    commodities: Commodities,
}

impl Elements for Whole {
    fn opened(&mut self, path: &[Tag]) {
        self.portfolios.opened(path);
        self.commodities.opened(path);
    }

    fn closed(&mut self, path: &[Tag], text: &str) -> Result<(), Refusal> {
        match path {
            [Tag::SpanFile, Tag::FileFormat] => self.format = Some(text.to_string()),
            [Tag::SpanFile, Tag::Created] => self.created = Some(created_of(text)?),
            [Tag::SpanFile, Tag::PointInTime, Tag::Date] => self.date = Some(date_of(text)?),
            [Tag::SpanFile, Tag::PointInTime, Tag::IsSetl] => {
                self.settlement = Some(text.to_string());
            }
            _ if path.contains(&Tag::InterSpreads) && !text.is_empty() => {
                return Err(Refusal::InterCommodity);
            }
            _ => {
                self.portfolios.closed(path, text)?;
                self.commodities.closed(path, text)?;
            }
        }
        Ok(())
    }
}

fn created_of(text: &str) -> Result<PrimitiveDateTime, Refusal> {
    let wanted = "a moment written YYYYMMDDhhmm";
    compact_moment(text).ok_or_else(|| bad_value("the creation time", FILE, text, wanted))
}

fn date_of(text: &str) -> Result<Date, Refusal> {
    let wanted = "a date written YYYYMMDD";
    compact_date(text).ok_or_else(|| bad_value("the date", FILE, text, wanted))
}

pub fn read_span(source: impl BufRead, name: SpanName) -> Result<SpanTable, Refusal> {
    let mut whole = Whole::default();
    stream(source, &mut whole)?;
    let format = whole.format.ok_or(Refusal::Missing("file format"))?;
    if format != FORMAT {
        return Err(not_modelled("the format", FILE, &format, FORMAT));
    }
    let created = whole.created.ok_or(Refusal::Missing("creation time"))?;
    let found = whole.date.ok_or(Refusal::Missing("date"))?;
    let named = name.date;
    if found != named {
        return Err(Refusal::Date { found, named });
    }
    let settlement = whole.settlement.ok_or(Refusal::Missing("isSetl"))?;
    let expected = match name.kind.is_settlement() {
        true => SETTLEMENT,
        false => NOT_SETTLEMENT,
    };
    if settlement != expected {
        return Err(Refusal::Kind {
            found: settlement,
            named: name.kind.name(),
        });
    }
    let commodities = joined(whole.portfolios.found, whole.commodities.found, named)?;
    Ok(SpanTable {
        created,
        commodities,
    })
}

fn joined(
    portfolios: BTreeMap<String, Drafted>,
    mut defined: BTreeMap<String, Defined>,
    date: Date,
) -> Result<BTreeMap<String, Commodity>, Refusal> {
    let mut commodities = BTreeMap::new();
    for (symbol, drafted) in portfolios {
        let Some(defined) = defined.remove(&symbol) else {
            return Err(Refusal::Incomplete(symbol, "combined commodity"));
        };
        let commodity = commodity_of(&symbol, drafted, defined, date)?;
        commodities.insert(symbol, commodity);
    }
    match defined.into_keys().next() {
        None => Ok(commodities),
        Some(symbol) => Err(Refusal::Incomplete(symbol, "portfolio")),
    }
}

fn commodity_of(
    symbol: &str,
    drafted: Drafted,
    defined: Defined,
    date: Date,
) -> Result<Commodity, Refusal> {
    let missing = |what| Refusal::Incomplete(symbol.to_string(), what);
    let price = drafted.price.ok_or_else(|| missing("underlying price"))?;
    if !defined.short_option_minimum {
        return Err(missing("short option minimum"));
    }
    let contracts = sorted_contracts(symbol, drafted.contracts)?;
    if !tiers_are_modelled(&defined.tiers, &contracts, date) {
        return Err(Refusal::ScanTiers(symbol.to_string()));
    }
    Ok(Commodity {
        price,
        spreads: sorted_spreads(symbol, defined)?,
        contracts,
    })
}

fn sorted_contracts(
    symbol: &str,
    mut contracts: Vec<(Contract, Risk)>,
) -> Result<Vec<(Contract, Risk)>, Refusal> {
    contracts.sort_by_key(|(contract, _)| *contract);
    let twice = contracts.windows(2).find(|pair| pair[0].0 == pair[1].0);
    match twice {
        None => Ok(contracts),
        Some(pair) => Err(Refusal::Twice(format!("{symbol}'s {:?}", pair[0].0))),
    }
}

fn sorted_spreads(symbol: &str, defined: Defined) -> Result<Vec<super::table::Spread>, Refusal> {
    let mut spreads = defined.spreads;
    spreads.sort_by_key(|(priority, _)| *priority);
    if spreads.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(Refusal::Twice(format!("{symbol}'s spread priority")));
    }
    Ok(spreads.into_iter().map(|(_, spread)| spread).collect())
}

fn tiers_are_modelled(tiers: &[(Date, Date)], contracts: &[(Contract, Risk)], date: Date) -> bool {
    let covers = |expiry: Date| {
        tiers
            .iter()
            .any(|(start, end)| *start <= expiry && expiry <= *end)
    };
    let expiries = || contracts.iter().map(|(contract, _)| contract.expiry());
    let today = expiries().filter(|expiry| *expiry == date).count();
    let shaped = match tiers {
        [_] => today == 0 || today == contracts.len(),
        [first, rest] => today > 0 && *first == (date, date) && rest.0 > date,
        _ => false,
    };
    shaped && expiries().all(covers)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/span/read.rs"]
mod tests;
