use crate::replay::grid::MILLIS;
use crate::replay::whatif::added::AddedLine;
use crate::replay::whatif::engine::{Charted, Of, an_hour_on};
pub use crate::replay::whatif::kept::MOST_CHARTS;
use crate::replay::whatif::kept::{Kept, refusal};
pub use crate::replay::whatif::setting::{
    Answer, Asked, Drawn, First, Job, Ranked, Refused, Setting, Shown, View, Work,
};
use serde_json::{Value, json};
use ssp_core::whatif::known::Known;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;

const IN_VIEW_AT_FIRST: [Of; 3] = [Of::Spot, Of::AtmStraddle, Of::HeldStraddle];

pub struct Shelf {
    kept: Mutex<Kept>,
    told: watch::Sender<u64>,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            kept: Mutex::default(),
            told: watch::channel(0).0,
        }
    }
}

impl Shelf {
    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self) {
        self.told.send_modify(|told| *told += 1);
    }

    pub fn told(&self) -> u64 {
        *self.told.borrow()
    }

    pub fn listen(&self) -> watch::Receiver<u64> {
        self.told.subscribe()
    }

    pub fn set(&self, asked: Asked, known: Known, reached: u64) -> u64 {
        let Asked { start, seed, line } = asked;
        let mut kept = self.lock();
        let (number, version) = (kept.given + 1, kept.version);
        let is_its = |before: &Kept| {
            let setting = before.setting.as_ref();
            setting.is_some_and(|setting| Arc::ptr_eq(&setting.start, &start))
        };
        let aside = kept.put_aside().filter(|before| is_its(before));
        *kept = Kept {
            aside,
            is_new: true,
            given: number,
            setting: Some(Arc::new(Setting {
                number,
                seed,
                line,
                start,
            })),
            settings: number,
            version,
            reached,
            newest: Some(Arc::new(known)),
            in_view: IN_VIEW_AT_FIRST.to_vec(),
            ..Kept::default()
        };
        drop(kept);
        self.tell();
        number
    }

    pub fn with_line(&self, line: Option<AddedLine>) -> Option<u64> {
        let mut kept = self.lock();
        let before = kept.setting.clone()?;
        let stands = kept.shown.as_ref()?.picture.known.clone();
        if before.line == line {
            return Some(before.number);
        }
        kept.aside = kept.put_aside();
        kept.is_new = true;
        kept.given += 1;
        kept.settings = kept.given;
        let number = kept.given;
        kept.setting = Some(Arc::new(Setting {
            number,
            seed: before.seed,
            line,
            start: Arc::clone(&before.start),
        }));
        let newest = kept.newest.take().or_else(|| kept.at_work.clone());
        kept.newest = newest.or(Some(stands));
        drop(kept);
        self.tell();
        Some(number)
    }

    pub fn clear(&self) {
        let mut kept = self.lock();
        *kept = Kept {
            settings: kept.given + 1,
            given: kept.given + 1,
            version: kept.version,
            ..Kept::default()
        };
        drop(kept);
        self.tell();
    }

    pub fn setting(&self) -> Option<Arc<Setting>> {
        self.lock().setting.clone()
    }

    pub fn reach(&self, second: u64) {
        self.lock().reached = second;
    }

    pub fn rewind(&self, second: u64) {
        self.lock().back_to(second);
    }

    pub fn hand(&self, known: Known) {
        self.lock().hand(Arc::new(known));
    }

    pub fn refuse(&self, refused: Refused) {
        self.lock().refuse(refused);
        self.tell();
    }

    pub fn work(&self, is_idle: bool) -> Option<Job> {
        let mut kept = self.lock();
        let setting = kept.setting.clone()?;
        let work = if is_idle {
            Work::Trace(kept.to_trace().cloned()?)
        } else if let Some(known) = kept.newest.take() {
            kept.at_work = Some(Arc::clone(&known));
            Work::Draw(known, kept.in_view.clone())
        } else {
            let shown = kept.shown.clone().filter(|_| !kept.asked.is_empty())?;
            Work::Chart(shown, std::mem::take(&mut kept.asked).into_iter().collect())
        };
        Some(Job { setting, work })
    }

    pub fn drawn(&self, (setting, second): (&Arc<Setting>, u64), drawn: Drawn) {
        let mut kept = self.lock();
        let is_in_force = kept.settings == setting.number;
        let known = kept.at_work.take_if(|_| is_in_force);
        if !kept.is_of(setting, second) {
            return;
        }
        kept.left_out.remove(&second);
        match (refusal(&drawn, second).filter(|_| kept.is_new), drawn) {
            (Some(refused), _) => {
                if !kept.is_due() {
                    kept.failed = Some((setting.number, refused.clone()));
                    if !kept.give_back(known) {
                        kept.refuse(refused);
                    }
                }
            }
            (None, Ok((picture, charts))) => {
                let edges = &picture.edges;
                let first = || First {
                    second,
                    lower: edges.lower.clone(),
                    upper: edges.upper.clone(),
                };
                kept.first.get_or_insert_with(|| Arc::new(first()));
                let hour = an_hour_on(edges);
                kept.ago.extend(hour.map(|edges| (second, edges)));
                kept.show(Arc::clone(setting), Arc::new(picture));
                kept.refused.take_if(|refused| refused.second <= second);
                (kept.is_new, kept.aside) = (false, None);
                if kept.ranked.is_none() {
                    let shown = kept.shown.as_ref();
                    kept.ranked = shown.map(|shown| Arc::new(Ranked::of(shown)));
                }
                kept.charts.clear();
                kept.keep(charts);
            }
            (None, Err((reason, words))) => kept.refuse(Refused {
                reason,
                words,
                second,
            }),
        }
        drop(kept);
        self.tell();
    }

    pub fn charted(&self, version: u64, charts: Vec<(Of, Charted)>) {
        let mut kept = self.lock();
        let same = |shown: &Shown| shown.version == version;
        if kept.shown.as_ref().is_some_and(same) {
            kept.keep(charts);
        }
        drop(kept);
        self.tell();
    }

    pub fn traced(&self, setting: &Arc<Setting>, second: u64, edges: Option<[f32; 2]>) {
        let mut kept = self.lock();
        if !kept.is_of(setting, second) {
            return;
        }
        kept.ago.extend(edges.map(|edges| (second, edges)));
        kept.left_out
            .entry(second)
            .and_modify(|known| *known = None);
        let shown = kept.shown.clone();
        if let Some(shown) = shown.filter(|_| kept.to_trace().is_none()) {
            kept.show(shown.setting, shown.picture);
            drop(kept);
            self.tell();
        }
    }

    pub fn first_of(&self, number: u64) -> Answer<Result<Shown, Refused>> {
        let kept = self.lock();
        let is_in_force = kept.settings == number;
        let failed = kept.failed.as_ref().filter(|(of, _)| *of == number);
        let shown = kept.shown.as_ref();
        if let Some(shown) = shown.filter(|shown| shown.setting.number == number) {
            return Answer::Ready(Ok(shown.clone()));
        }
        match failed {
            Some((_, refused)) if !(is_in_force && kept.is_due()) => {
                Answer::Ready(Err(refused.clone()))
            }
            _ if is_in_force => Answer::NotYet,
            _ => Answer::Gone,
        }
    }

    pub fn view(&self, asked: &[Of]) -> Answer<View> {
        let mut kept = self.lock();
        if kept.setting.is_none() {
            return Answer::Gone;
        }
        kept.in_view = asked.to_vec();
        let lacking = asked.iter().filter(|of| !kept.charts.contains_key(of));
        let lacking: Vec<Of> = lacking.copied().collect();
        let Some(shown) = kept.shown.clone().filter(|_| lacking.is_empty()) else {
            kept.asked.extend(lacking);
            return Answer::NotYet;
        };
        let charts = asked.iter().filter_map(|of| kept.charts.get_key_value(of));
        Answer::Ready(View {
            shown,
            charts: charts.map(|(of, chart)| (*of, chart.clone())).collect(),
            first: kept.first.clone(),
            ago: kept.ago.clone(),
            kept: kept.ranked.clone(),
        })
    }

    pub fn keep(&self, version: u64) -> Answer<Shown> {
        let mut kept = self.lock();
        let Some(shown) = kept.shown.clone() else {
            return Answer::Gone;
        };
        if shown.version != version {
            return Answer::NotYet;
        }
        kept.ranked = Some(Arc::new(Ranked::of(&shown)));
        Answer::Ready(shown)
    }

    pub fn first_second(&self) -> Option<u64> {
        self.lock().first.as_ref().map(|first| first.second)
    }

    pub fn shown(&self) -> Option<Shown> {
        self.lock().shown.clone()
    }

    pub fn state(&self, is_at_another: bool, near: Value) -> Value {
        let kept = self.lock();
        if kept.setting.is_none() {
            return Value::Null;
        }
        let minute = kept.shown.as_ref();
        let minute = minute.map(|shown| shown.picture.known.second() * MILLIS);
        let refused = kept.refused.as_ref();
        let refused =
            refused.map(|refused| json!({"reason": refused.reason, "ts": refused.second * MILLIS}));
        json!({
            "version": kept.version,
            "minute_ts": minute,
            "left_out": kept.left_out.len(),
            "waiting": kept.newest.is_some() && is_at_another,
            "refused": refused,
            "near": near,
        })
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/whatif/shelf.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/whatif/shelf_refused.rs"]
mod refused_tests;
