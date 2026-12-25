mod by_name;
mod charges;
mod day;
mod lots;
mod rows;
mod words;

pub use charges::{BareCharge, ChargeStandIn, charges_from, stood_in_charges};
pub use day::OnADay;
pub use lots::{BareLots, Listed, LotStandIn, NoLot, bare_lots, lots_from};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandIns {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lot_sizes: Vec<LotStandIn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charges: Vec<ChargeStandIn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no_lot: Vec<NoLot>,
}

impl StandIns {
    pub fn is_empty(&self) -> bool {
        self.lot_sizes.is_empty() && self.charges.is_empty() && self.no_lot.is_empty()
    }

    pub fn sentences(&self, underlying: &str) -> Vec<String> {
        let lots = self.lot_sizes.iter().map(LotStandIn::sentence);
        let none = self.no_lot.iter().map(NoLot::sentence);
        let charges = words::charge_sentences(underlying, &self.charges);
        lots.chain(none).chain(charges).collect()
    }
}
