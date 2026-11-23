use super::compact::CompactError;
use super::table::{Commodity, Contract, Risk, SCENARIOS, Spread};
use crate::results::trades::OptionType;
use time::Date;

const FUTURE: i64 = 0;
const CALL: i64 = 1;
const PUT: i64 = 2;
const NUMBER_BYTES: usize = 8;

type Number = fn(&(Contract, Risk)) -> i64;

const CONTRACT_COLUMNS: [Number; 5] = [
    |(contract, _)| kind_of(contract),
    |(contract, _)| i64::from(contract.expiry().to_julian_day()),
    |(contract, _)| strike_of(contract),
    |(_, risk)| risk.price,
    |(_, risk)| risk.delta_micro,
];

fn kind_of(contract: &Contract) -> i64 {
    match contract {
        Contract::Future { .. } => FUTURE,
        Contract::Option {
            side: OptionType::Ce,
            ..
        } => CALL,
        Contract::Option {
            side: OptionType::Pe,
            ..
        } => PUT,
    }
}

fn strike_of(contract: &Contract) -> i64 {
    match contract {
        Contract::Future { .. } => 0,
        Contract::Option { strike, .. } => *strike,
    }
}

fn push(bytes: &mut Vec<u8>, number: i64) {
    bytes.extend(number.to_le_bytes());
}

fn push_column(bytes: &mut Vec<u8>, numbers: impl Iterator<Item = i64>) {
    let mut before = 0i64;
    for number in numbers {
        push(bytes, number.wrapping_sub(before));
        before = number;
    }
}

pub(super) fn encode(commodity: &Commodity) -> Vec<u8> {
    let mut bytes = Vec::new();
    push(&mut bytes, commodity.price);
    push(&mut bytes, commodity.spreads.len() as i64);
    for spread in &commodity.spreads {
        push(&mut bytes, i64::from(spread.near.to_julian_day()));
        push(&mut bytes, i64::from(spread.far.to_julian_day()));
        push(&mut bytes, spread.rate);
    }
    push(&mut bytes, commodity.contracts.len() as i64);
    for number in CONTRACT_COLUMNS {
        push_column(&mut bytes, commodity.contracts.iter().map(number));
    }
    for scenario in 0..SCENARIOS {
        let losses = commodity
            .contracts
            .iter()
            .map(|(_, risk)| risk.losses[scenario]);
        push_column(&mut bytes, losses);
    }
    bytes
}

struct Numbers<'a> {
    bytes: &'a [u8],
}

impl Numbers<'_> {
    fn next(&mut self) -> Result<i64, CompactError> {
        let (number, rest) = self
            .bytes
            .split_first_chunk::<NUMBER_BYTES>()
            .ok_or(CompactError::Damaged)?;
        self.bytes = rest;
        Ok(i64::from_le_bytes(*number))
    }

    fn count(&mut self) -> Result<usize, CompactError> {
        let count = usize::try_from(self.next()?).map_err(|_| CompactError::Damaged)?;
        match count <= self.bytes.len() / NUMBER_BYTES {
            true => Ok(count),
            false => Err(CompactError::Damaged),
        }
    }

    fn column(&mut self, count: usize) -> Result<Vec<i64>, CompactError> {
        let mut before = 0i64;
        (0..count)
            .map(|_| {
                before = before.wrapping_add(self.next()?);
                Ok(before)
            })
            .collect()
    }
}

fn date_of(julian: i64) -> Result<Date, CompactError> {
    let julian = i32::try_from(julian).map_err(|_| CompactError::Damaged)?;
    Date::from_julian_day(julian).map_err(|_| CompactError::Damaged)
}

fn contract_of(kind: i64, expiry: Date, strike: i64) -> Result<Contract, CompactError> {
    let side = match kind {
        FUTURE => return Ok(Contract::Future { expiry }),
        CALL => OptionType::Ce,
        PUT => OptionType::Pe,
        _ => return Err(CompactError::Damaged),
    };
    Ok(Contract::Option {
        expiry,
        side,
        strike,
    })
}

fn spreads_of(numbers: &mut Numbers<'_>) -> Result<Vec<Spread>, CompactError> {
    let count = numbers.count()?;
    (0..count)
        .map(|_| {
            Ok(Spread {
                near: date_of(numbers.next()?)?,
                far: date_of(numbers.next()?)?,
                rate: numbers.next()?,
            })
        })
        .collect()
}

fn contracts_of(numbers: &mut Numbers<'_>) -> Result<Vec<(Contract, Risk)>, CompactError> {
    let count = numbers.count()?;
    let kinds = numbers.column(count)?;
    let expiries = numbers.column(count)?;
    let strikes = numbers.column(count)?;
    let prices = numbers.column(count)?;
    let deltas = numbers.column(count)?;
    let losses: Vec<Vec<i64>> = (0..SCENARIOS)
        .map(|_| numbers.column(count))
        .collect::<Result<_, _>>()?;
    (0..count)
        .map(|at| {
            let contract = contract_of(kinds[at], date_of(expiries[at])?, strikes[at])?;
            let risk = Risk {
                price: prices[at],
                delta_micro: deltas[at],
                losses: std::array::from_fn(|scenario| losses[scenario][at]),
            };
            Ok((contract, risk))
        })
        .collect()
}

pub(super) fn decode(bytes: &[u8]) -> Result<Commodity, CompactError> {
    let mut numbers = Numbers { bytes };
    let commodity = Commodity {
        price: numbers.next()?,
        spreads: spreads_of(&mut numbers)?,
        contracts: contracts_of(&mut numbers)?,
    };
    match numbers.bytes.is_empty() {
        true => Ok(commodity),
        false => Err(CompactError::Damaged),
    }
}
