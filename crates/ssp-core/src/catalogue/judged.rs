use crate::catalogue::object::{InstrumentEntry, Reason};
use crate::splits::StockSplit;
use crate::stand_ins::{BareLots, ChargeStandIn, StandIns};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Judged {
    pub(crate) reasons: Vec<Reason>,
    pub(crate) bare_lots: Option<BareLots>,
    pub(crate) charges: Vec<ChargeStandIn>,
}

impl Judged {
    pub(crate) fn refused(reasons: impl IntoIterator<Item = Reason>) -> Self {
        Self {
            reasons: reasons.into_iter().collect(),
            ..Self::default()
        }
    }

    pub(crate) fn and(mut self, other: Self) -> Self {
        self.reasons.extend(other.reasons);
        self.charges.extend(other.charges);
        self.bare_lots = self.bare_lots.or(other.bare_lots);
        self
    }

    pub(crate) fn on_own_rows(&self) -> bool {
        self.reasons.is_empty() && self.bare_lots.is_none() && self.charges.is_empty()
    }
}

impl InstrumentEntry {
    pub(crate) fn judged(mut self, judged: Judged) -> Self {
        let Judged {
            reasons,
            bare_lots,
            charges,
        } = judged;
        self.backtestable = Some(reasons.is_empty());
        self.reasons = Some(reasons);
        self.bare_lots = bare_lots;
        self.stand_ins = StandIns {
            charges,
            ..StandIns::default()
        };
        self.stand_in_lots(&[]);
        self
    }

    pub(crate) fn join_stand_ins(&mut self, other: &Self) {
        self.stand_ins.join(other.stand_ins.clone());
        match (&mut self.bare_lots, &other.bare_lots) {
            (Some(held), Some(more)) => held.join(more.clone()),
            (held, more) => *held = held.take().or_else(|| more.clone()),
        }
    }

    pub(crate) fn stand_in_lots(&mut self, splits: &[StockSplit]) {
        if let Some(bare) = &self.bare_lots {
            (self.stand_ins.lot_sizes, self.stand_ins.no_lot) = bare.stood_in(splits);
        }
    }
}
