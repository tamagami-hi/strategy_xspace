use crate::exchange::Exchange;
use crate::tables::{ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, InstrumentKind};
use std::path::Path;
use time::Date;
use time::macros::format_description;

const SEEDED: &str = "migrations/0002_seed_costs.sql";
const STOCK_OPTION: &str = "crates/ssp-app/src/admin/stock_option_rows.sql";
const STOCK_FUTURE_DELIVERY: &str = "crates/ssp-app/src/admin/stock_future_rows.sql";
const FIELDS: usize = 8;

fn date_of(text: &str) -> Option<Date> {
    Date::parse(text, format_description!("[year]-[month]-[day]")).ok()
}

fn rows_of(file: &str, kind: InstrumentKind) -> Vec<ChargeRow> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(file);
    let text = std::fs::read_to_string(path).unwrap();
    let mut rows = Vec::new();
    for line in text.lines().filter_map(|line| line.strip_prefix("    (")) {
        let fields: Vec<&str> = line
            .split(", ")
            .take(FIELDS)
            .map(|field| field.trim_matches('\''))
            .collect();
        let named = |find: fn(&str) -> Option<InstrumentKind>| fields.iter().find_map(|f| find(f));
        let other = named(InstrumentKind::from_name).is_some_and(|named| named != kind);
        let component = fields.iter().find_map(|f| ChargeComponent::from_name(f));
        let Some(component) = component.filter(|_| !other) else {
            continue;
        };
        let basis = fields.iter().find_map(|f| ChargeBasis::from_name(f));
        let applies_to = fields.iter().find_map(|f| f.strip_prefix('{'));
        let exchange = fields.iter().find_map(|f| Exchange::from_name(f));
        let exchanges = exchange.map_or(vec![Exchange::Nse, Exchange::Bse], |one| vec![one]);
        rows.extend(exchanges.into_iter().map(|exchange| {
            ChargeRow {
                id: 0,
                exchange,
                instrument_kind: kind,
                component,
                side: fields
                    .iter()
                    .find_map(|f| ChargeSide::from_name(f))
                    .unwrap(),
                basis: basis.unwrap_or(ChargeBasis::SettlementValue),
                rate_ppb: fields.iter().find_map(|f| f.parse().ok()).unwrap(),
                applies_to: applies_to.map(|listed| {
                    let names = listed.trim_end_matches('}').split(',');
                    names.filter_map(ChargeComponent::from_name).collect()
                }),
                effective_from: fields.iter().find_map(|f| date_of(f)).unwrap(),
                verified: false,
            }
        }));
    }
    rows
}

pub fn stock_seed_rows() -> Vec<ChargeRow> {
    let rows = [
        rows_of(SEEDED, InstrumentKind::StockFuture),
        rows_of(STOCK_FUTURE_DELIVERY, InstrumentKind::StockFuture),
        rows_of(STOCK_OPTION, InstrumentKind::StockOption),
    ];
    let numbered = (1..).zip(rows.into_iter().flatten());
    numbered.map(|(id, row)| ChargeRow { id, ..row }).collect()
}
