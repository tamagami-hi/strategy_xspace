use super::{Imported, ImportedLeg, Manual};
use crate::replay::book::{Leg, ManualBook};
use crate::replay::refusal::Refusal;
use serde_json::Value;
use ssp_core::view::{Holds, View};

impl Manual<'_> {
    fn imported_leg<D: Holds>(
        &self,
        view: &View<'_, D>,
        second: u64,
        leg: ImportedLeg,
    ) -> Result<Leg, Refusal> {
        self.in_day(view, second, &leg.instrument)?;
        let lot = self.lot_of(&leg.instrument, leg.lots)?;
        Ok(Leg {
            id: 0,
            instrument: leg.instrument,
            security_id: self.security_of(&leg.instrument),
            side: leg.side,
            lots: leg.lots,
            lot,
            entry_paise: leg.entry_paise,
            entry_second: leg.entry_second,
            exits: leg.exits,
        })
    }

    pub(super) fn import<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        second: u64,
        imported: Imported,
    ) -> Result<Value, Refusal> {
        if imported.underlying != self.rows.underlying {
            return Err(Refusal::AnotherUnderlying {
                book: imported.underlying,
                replay: self.rows.underlying.clone(),
            });
        }
        let legs = imported.legs.into_iter().enumerate().map(|(at, leg)| {
            let refused = |refusal| Refusal::InLeg {
                leg: at,
                refusal: Box::new(refusal),
            };
            self.imported_leg(view, second, leg).map_err(refused)
        });
        let legs = legs.collect::<Result<Vec<Leg>, Refusal>>()?;
        self.book = ManualBook::replaced(legs).map_err(|_| Refusal::BookFull)?;
        Ok(self.view(view, second))
    }
}
