use super::{Imported, ImportedLeg, Manual};
use crate::replay::book::{Instrument, Leg, ManualBook};
use crate::replay::keyed::KeyedOrders;
use crate::replay::refusal::{Refusal, day_of};
use serde_json::Value;
use ssp_core::view::{Holds, View};

struct Booked {
    exit: bool,
    second: u64,
    paise: i64,
}

impl Manual {
    fn checked<D: Holds>(
        &self,
        view: &View<D>,
        reached: u64,
        instrument: &Instrument,
        booked: Booked,
    ) -> Result<(), Refusal> {
        let (second, replay) = (booked.second, self.rows.date);
        if day_of(second) != Some(replay) {
            return Err(Refusal::OffDay { second, replay });
        }
        if second > reached {
            return Err(Refusal::AfterReplay { second, reached });
        }
        let day_paise = self.quote(view, second, instrument)?.price_paise;
        match day_paise == booked.paise {
            true => Ok(()),
            false => Err(Refusal::OtherPrice {
                exit: booked.exit,
                second,
                book_paise: booked.paise,
                day_paise,
            }),
        }
    }

    fn imported_leg<D: Holds>(
        &self,
        view: &View<D>,
        second: u64,
        leg: ImportedLeg,
    ) -> Result<Leg, Refusal> {
        self.in_day(view, second, &leg.instrument)?;
        let lot = self.lot_of(&leg.instrument, leg.lots)?;
        let entry = Booked {
            exit: false,
            second: leg.entry_second,
            paise: leg.entry_paise,
        };
        self.checked(view, second, &leg.instrument, entry)?;
        for exit in &leg.exits {
            let booked = Booked {
                exit: true,
                second: exit.second,
                paise: exit.price_paise,
            };
            self.checked(view, second, &leg.instrument, booked)?;
        }
        let key = self.key_of(&leg.instrument).map_err(Refusal::Key)?;
        Ok(Leg {
            id: 0,
            instrument: leg.instrument,
            key,
            side: leg.side,
            lots: leg.lots,
            lot,
            entry_paise: leg.entry_paise,
            entry_second: leg.entry_second,
            exits: leg.exits,
            made_by: None,
        })
    }

    pub(super) fn import<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        imported: Imported,
    ) -> Result<Value, Refusal> {
        if imported.date != self.rows.date {
            return Err(Refusal::AnotherDay {
                book: imported.date,
                replay: self.rows.date,
            });
        }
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
        self.rules.clear_all();
        self.keyed = KeyedOrders::default();
        Ok(self.view(view, second))
    }
}
