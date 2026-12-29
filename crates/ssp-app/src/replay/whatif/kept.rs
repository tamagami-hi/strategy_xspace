use crate::replay::whatif::engine::{AN_HOUR_SECONDS, Charted, Of, Picture};
use crate::replay::whatif::setting::{Drawn, First, Ranked, Refused, Setting, Shown};
use ssp_core::whatif::known::Known;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const MOST_CHARTS: usize = 8;
pub const CHARTS_KEPT: usize = 3 * MOST_CHARTS;
const NO_SUCH_LINE: &str = "the added line cannot be drawn from this minute";

#[derive(Clone, Default)]
pub struct Kept {
    pub setting: Option<Arc<Setting>>,
    pub settings: u64,
    pub given: u64,
    pub is_new: bool,
    pub version: u64,
    pub reached: u64,
    pub newest: Option<Arc<Known>>,
    pub at_work: Option<Arc<Known>>,
    pub left_out: BTreeMap<u64, Option<Arc<Known>>>,
    pub in_view: Vec<Of>,
    pub asked: BTreeSet<Of>,
    pub shown: Option<Shown>,
    pub ranked: Option<Arc<Ranked>>,
    pub charts: BTreeMap<Of, Charted>,
    pub first: Option<Arc<First>>,
    pub ago: BTreeMap<u64, [f32; 2]>,
    pub refused: Option<Refused>,
    pub failed: Option<(u64, Refused)>,
    pub aside: Option<Box<Self>>,
}

fn until<T>(held: &mut BTreeMap<u64, T>, second: u64) {
    held.retain(|at, _| *at <= second);
}

pub fn refusal(drawn: &Drawn, second: u64) -> Option<Refused> {
    let (reason, words) = match drawn {
        Ok((picture, _)) => {
            let reason = picture.added.as_ref()?.as_ref().err()?;
            (*reason, NO_SUCH_LINE.to_string())
        }
        Err((reason, words)) => (*reason, words.clone()),
    };
    Some(Refused {
        reason,
        words,
        second,
    })
}

impl Kept {
    pub fn is_of(&self, setting: &Setting, second: u64) -> bool {
        self.settings == setting.number && second <= self.reached
    }

    pub fn is_due(&self) -> bool {
        self.newest.is_some() || self.at_work.is_some()
    }

    pub fn to_trace(&self) -> Option<&Arc<Known>> {
        self.left_out.values().flatten().next()
    }

    pub fn show(&mut self, setting: Arc<Setting>, picture: Arc<Picture>) {
        self.version += 1;
        self.shown = Some(Shown {
            version: self.version,
            setting,
            picture,
        });
    }

    pub fn keep(&mut self, charts: Vec<(Of, Charted)>) {
        let made: BTreeSet<Of> = charts.iter().map(|(of, _)| *of).collect();
        self.asked.retain(|of| !made.contains(of));
        self.charts.extend(charts);
        if self.charts.len() > CHARTS_KEPT {
            let in_view = &self.in_view;
            self.charts
                .retain(|of, _| made.contains(of) || in_view.contains(of));
        }
    }

    pub fn hand(&mut self, known: Arc<Known>) {
        let second = known.second();
        let older = self.newest.replace(known);
        if let Some(older) = older.filter(|older| older.second() != second) {
            let an_hour_on = older.second() + AN_HOUR_SECONDS;
            let is_traced = an_hour_on <= older.hours().close;
            self.left_out
                .insert(older.second(), is_traced.then_some(older));
        }
    }

    pub fn refuse(&mut self, refused: Refused) {
        let stands = self.refused.as_ref().map(|stands| stands.second);
        if stands.is_none_or(|stands| stands <= refused.second) {
            self.refused = Some(refused);
        }
    }

    pub fn back_to(&mut self, second: u64) {
        self.reached = second;
        self.newest.take_if(|known| known.second() > second);
        until(&mut self.left_out, second);
        until(&mut self.ago, second);
        self.first.take_if(|first| first.second > second);
        self.refused.take_if(|refused| refused.second > second);
        let later = |shown: &mut Shown| shown.picture.known.second() > second;
        self.ranked.take_if(|ranked| ranked.known.second() > second);
        if self.shown.take_if(later).is_some() {
            self.charts.clear();
        }
        if let Some(aside) = &mut self.aside {
            aside.back_to(second);
        }
    }

    pub fn put_aside(&mut self) -> Option<Box<Self>> {
        if self.is_new || self.setting.is_none() {
            return self.aside.take();
        }
        Some(Box::new(self.clone()))
    }

    pub fn give_back(&mut self, latest: Option<Arc<Known>>) -> bool {
        let Some(before) = self.aside.take() else {
            return false;
        };
        let refusals = (self.refused.take(), self.failed.take());
        let left_out = std::mem::take(&mut self.left_out);
        *self = Self {
            given: self.given,
            version: self.version,
            reached: self.reached,
            failed: refusals.1,
            ..*before
        };
        for (second, known) in left_out {
            self.left_out.entry(second).or_insert(known);
        }
        if let Some(refused) = refusals.0 {
            self.refuse(refused);
        }
        let stands = self.shown.as_ref();
        let stands = stands.map(|shown| shown.picture.known.second());
        let mut due = [self.newest.take(), self.at_work.take(), latest]
            .map(|known| known.filter(|known| stands.is_none_or(|stands| stands < known.second())));
        due.sort_by_key(|known| known.as_ref().map(|known| known.second()));
        due.into_iter().flatten().for_each(|known| self.hand(known));
        if let Some(shown) = self.shown.take() {
            self.show(shown.setting, shown.picture);
        }
        true
    }
}
