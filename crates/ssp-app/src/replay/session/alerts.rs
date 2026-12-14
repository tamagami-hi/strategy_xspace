use super::Session;
use crate::replay::alert_market::book_delta;
use crate::replay::alerts::{AlertAsked, Quotes, Readings, alert_view, alerts_view};
use crate::replay::refusal::Refusal;
use crate::replay::step_day::StepDay;
use serde_json::{Value, json};
use ssp_core::clock::replay::Moved;
use ssp_core::view::View;

impl<D: StepDay> Session<'_, D> {
    fn readings_on(&self, view: &View<'_, D>, second: u64, delta: bool) -> Readings {
        let Some(manual) = &self.manual else {
            return Readings::default();
        };
        let price = |instrument: &_| manual.price(view, second, instrument);
        let chain = || self.quotes.as_ref().and_then(View::latest);
        Readings {
            mtm_paise: manual.book_at(second).total(price),
            spot_paise: self.priced.spot_and_vix(view).0,
            delta: delta.then(|| book_delta(manual, chain(), second)).flatten(),
        }
    }

    fn quotes_at(&mut self, second: u64) {
        if let Some(quotes) = self.quotes.as_mut() {
            quotes.advance(second);
        }
    }

    pub(in crate::replay) fn quotes_held(&self) -> bool {
        self.quotes.is_some()
    }

    pub(super) fn alerts_held(&self) -> Value {
        match self.manual {
            Some(_) => alerts_view(&self.alerts),
            None => Value::Null,
        }
    }

    pub(in crate::replay) fn alerts_asked(
        &mut self,
        asked: AlertAsked,
        quotes: Quotes,
    ) -> Result<Value, Refusal> {
        let Some(manual) = &self.manual else {
            return Err(Refusal::StrategyAttached);
        };
        if let (None, Some(quotes)) = (&self.quotes, quotes) {
            self.quotes = Some(View::new(quotes, manual.registry()));
        }
        let second = self.replay.second();
        self.quotes_at(second);
        let now = |delta| self.readings_on(self.replay.view(), second, delta);
        match asked {
            AlertAsked::List => Ok(json!({ "alerts": alerts_view(&self.alerts) })),
            AlertAsked::Add(rule) => {
                let readings = now(rule.needs_delta());
                let added = self.alerts.add(rule, second, &readings)?;
                Ok(alert_view(&added))
            }
            AlertAsked::Edit(id, rule) => {
                let readings = now(rule.needs_delta());
                let edited = self.alerts.edit(id, rule, second, &readings)?;
                Ok(alert_view(&edited))
            }
            AlertAsked::Remove(id) => self.alerts.remove(id).map(|()| Value::Null),
        }
    }

    pub(super) fn alerts_moved(&mut self, moved: Moved) {
        if self.manual.is_none() || !self.alerts.armed() {
            return;
        }
        let (back, to) = (moved.backwards(), moved.to());
        let seconds = match back {
            true => to..=to,
            false => moved.from() + 1..=to,
        };
        for second in seconds {
            let delta = self.alerts.wants_delta();
            let Some(watch) = self.watch.as_mut() else {
                return;
            };
            watch.advance(second);
            if delta {
                self.quotes_at(second);
            }
            let Some(watch) = self.watch.as_ref() else {
                return;
            };
            let readings = self.readings_on(watch, second, delta);
            match back {
                true => self.alerts.rewound(&readings),
                false => self.alerts.check(second, &readings),
            }
            if !self.alerts.armed() {
                return;
            }
        }
    }
}
