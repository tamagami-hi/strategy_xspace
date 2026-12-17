use super::{Asked, Manual};
use crate::replay::book::{NotPlaced, NotUndone, Order};
use crate::replay::book_view::{Filled, fill_view};
use crate::replay::keyed::{Ordered, Seen};
use crate::replay::refusal::Refusal;
use crate::replay::refused::RefusedOrder;
use serde_json::{Value, json};
use ssp_core::view::{Holds, View};

impl Manual {
    pub(super) fn order<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        asked: &Asked,
    ) -> Result<Value, Refusal> {
        let ordered = Ordered {
            instrument: asked.instrument,
            side: asked.side,
            lots: asked.lots,
            second: asked.second,
        };
        if let Some(key) = asked.key {
            match self.keyed.seen(key, &ordered, second) {
                Seen::New => {}
                Seen::Reused => return Err(Refusal::KeyReused),
                Seen::Hidden { filled } => {
                    return Err(Refusal::AheadOfReplay {
                        asked: filled,
                        reached: second,
                    });
                }
                Seen::Repeated(fill) => return Ok(self.repeated(view, second, fill)),
            }
        }
        let placed = self.placed(view, second, asked);
        if let Some(key) = asked.key {
            let at = asked.second.unwrap_or(second);
            self.keyed.keep(key, ordered, at, &placed);
        }
        placed
    }

    pub(super) fn undo<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        leg: u16,
    ) -> Result<Value, Refusal> {
        let undone = self.book.undo(leg, second);
        undone.map_err(|refused| match refused {
            NotUndone::NoLeg => Refusal::NoLeg { leg, second },
            NotUndone::Exited { exit_second } => Refusal::LegExited { leg, exit_second },
            NotUndone::MadeByRules { root } => Refusal::MadeByRules { leg, root },
        })?;
        self.rules.forget(leg);
        Ok(self.view(view, second))
    }

    fn repeated<D: Holds>(&self, view: &View<D>, second: u64, mut fill: Value) -> Value {
        fill["book"] = self.view(view, second);
        fill["repeated"] = json!(true);
        fill
    }

    fn placed<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        asked: &Asked,
    ) -> Result<Value, Refusal> {
        let at = asked.second.unwrap_or(second);
        let placed = match at > second {
            true => Err(Refusal::AheadOfReplay {
                asked: at,
                reached: second,
            }),
            false => self.place(view, at, asked),
        };
        if let Err(refusal) = &placed {
            self.refused.keep(RefusedOrder {
                second: at,
                instrument: asked.instrument,
                side: asked.side,
                lots: asked.lots,
                refusal: refusal.clone(),
                key: self.key_of(&asked.instrument).ok(),
            });
        }
        placed
    }

    fn place<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        asked: &Asked,
    ) -> Result<Value, Refusal> {
        self.in_day(view, second, &asked.instrument)?;
        let lot = self.lot_of(&asked.instrument, asked.lots)?;
        let quote = self.quote(view, second, &asked.instrument)?;
        let key = self.key_of(&asked.instrument).map_err(Refusal::Key)?;
        let order = Order {
            instrument: asked.instrument,
            key,
            side: asked.side,
            lots: asked.lots,
            lot,
        };
        let placed = self.book.place(&order, second, quote.price_paise);
        let placed = placed.map_err(|refused| match refused {
            NotPlaced::Full => Refusal::BookFull,
            NotPlaced::ClosedLater { leg, exit_second } => Refusal::ClosedLater {
                leg,
                exit_second,
                second,
            },
        })?;
        let filled = Filled {
            order: &order,
            placed: &placed,
            second,
            price_paise: quote.price_paise,
            price_ms: quote.price_ms,
        };
        Ok(fill_view(&filled, self.view(view, second)))
    }
}
