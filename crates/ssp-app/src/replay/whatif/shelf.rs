use crate::replay::grid::MILLIS;
use crate::replay::whatif::added::AddedLine;
use crate::replay::whatif::engine::{AN_HOUR_SECONDS, Charted, Of, Picture, an_hour_on};
use serde_json::{Value, json};
use ssp_core::whatif::known::Known;
use ssp_core::whatif::start::Start;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;

pub const MOST_CHARTS: usize = 8;
const CHARTS_KEPT: usize = 3 * MOST_CHARTS;
const IN_VIEW_AT_FIRST: [Of; 2] = [Of::Spot, Of::AtmStraddle];

#[derive(Debug)]
pub struct Setting {
    pub number: u64,
    pub seed: u64,
    pub line: Option<AddedLine>,
    pub start: Arc<Start>,
}

impl Setting {
    pub fn asked(&self) -> Asked {
        Asked {
            start: Arc::clone(&self.start),
            seed: self.seed,
            line: self.line.clone(),
        }
    }
}

pub struct Asked {
    pub start: Arc<Start>,
    pub seed: u64,
    pub line: Option<AddedLine>,
}

#[derive(Debug, Clone)]
pub struct Shown {
    pub version: u64,
    pub setting: Arc<Setting>,
    pub picture: Arc<Picture>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub reason: &'static str,
    pub words: String,
    pub second: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct First {
    pub second: u64,
    pub lower: Vec<f32>,
    pub upper: Vec<f32>,
}

#[derive(Debug)]
pub enum Work {
    Draw(Arc<Known>, Vec<Of>),
    Chart(Shown, Vec<Of>),
    Trace(Arc<Known>),
}

#[derive(Debug)]
pub struct Job {
    pub setting: Arc<Setting>,
    pub work: Work,
}

#[derive(Debug, Clone)]
pub struct View {
    pub shown: Shown,
    pub charts: Vec<(Of, Charted)>,
    pub first: Option<Arc<First>>,
    pub ago: BTreeMap<u64, [f32; 2]>,
    pub kept: Option<Shown>,
}

#[derive(Debug, Clone)]
pub enum Answer<T> {
    Ready(T),
    NotYet,
    Gone,
}

pub type Drawn = Result<(Picture, Vec<(Of, Charted)>), (&'static str, String)>;

#[derive(Default)]
struct Kept {
    setting: Option<Arc<Setting>>,
    settings: u64,
    version: u64,
    reached: u64,
    newest: Option<Arc<Known>>,
    left_out: BTreeMap<u64, Option<Arc<Known>>>,
    in_view: Vec<Of>,
    asked: BTreeSet<Of>,
    shown: Option<Shown>,
    ranked: Option<Shown>,
    charts: BTreeMap<Of, Charted>,
    first: Option<Arc<First>>,
    ago: BTreeMap<u64, [f32; 2]>,
    refused: Option<Refused>,
}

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

fn until<T>(held: &mut BTreeMap<u64, T>, second: u64) {
    held.retain(|at, _| *at <= second);
}

impl Kept {
    fn is_of(&self, setting: &Setting, second: u64) -> bool {
        self.settings == setting.number && second <= self.reached
    }

    fn to_trace(&self) -> Option<&Arc<Known>> {
        self.left_out.values().flatten().next()
    }

    fn show(&mut self, setting: Arc<Setting>, picture: Arc<Picture>) {
        self.version += 1;
        self.shown = Some(Shown {
            version: self.version,
            setting,
            picture,
        });
    }

    fn keep(&mut self, charts: Vec<(Of, Charted)>) {
        let made: BTreeSet<Of> = charts.iter().map(|(of, _)| *of).collect();
        self.asked.retain(|of| !made.contains(of));
        self.charts.extend(charts);
        if self.charts.len() > CHARTS_KEPT {
            let in_view = &self.in_view;
            self.charts
                .retain(|of, _| made.contains(of) || in_view.contains(of));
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
        let (number, version) = (kept.settings + 1, kept.version);
        *kept = Kept {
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

    pub fn clear(&self) {
        let mut kept = self.lock();
        *kept = Kept {
            settings: kept.settings + 1,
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
        let mut kept = self.lock();
        kept.reached = second;
        kept.newest.take_if(|known| known.second() > second);
        until(&mut kept.left_out, second);
        until(&mut kept.ago, second);
        kept.first.take_if(|first| first.second > second);
        kept.refused.take_if(|refused| refused.second > second);
        let later = |shown: &mut Shown| shown.picture.known.second() > second;
        kept.ranked.take_if(later);
        if kept.shown.take_if(later).is_some() {
            kept.charts.clear();
        }
    }

    pub fn hand(&self, known: Known) {
        let mut kept = self.lock();
        if let Some(older) = kept.newest.replace(Arc::new(known)) {
            let an_hour_on = older.second() + AN_HOUR_SECONDS;
            let is_traced = an_hour_on <= older.hours().close;
            kept.left_out
                .insert(older.second(), is_traced.then_some(older));
        }
    }

    pub fn refuse(&self, refused: Refused) {
        self.lock().refused = Some(refused);
        self.tell();
    }

    pub fn work(&self, is_idle: bool) -> Option<Job> {
        let mut kept = self.lock();
        let setting = kept.setting.clone()?;
        let work = if is_idle {
            Work::Trace(kept.to_trace().cloned()?)
        } else if let Some(known) = kept.newest.take() {
            Work::Draw(known, kept.in_view.clone())
        } else {
            let shown = kept.shown.clone().filter(|_| !kept.asked.is_empty())?;
            Work::Chart(shown, std::mem::take(&mut kept.asked).into_iter().collect())
        };
        Some(Job { setting, work })
    }

    pub fn drawn(&self, (setting, second): (&Arc<Setting>, u64), drawn: Drawn) {
        let mut kept = self.lock();
        if !kept.is_of(setting, second) {
            return;
        }
        kept.left_out.remove(&second);
        match drawn {
            Ok((picture, charts)) => {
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
                kept.refused = None;
                if kept.ranked.is_none() {
                    kept.ranked = kept.shown.clone();
                }
                kept.charts.clear();
                kept.keep(charts);
            }
            Err((reason, words)) => {
                kept.refused = Some(Refused {
                    reason,
                    words,
                    second,
                });
            }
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
        if kept.settings != number {
            return Answer::Gone;
        }
        let refused = kept.refused.clone().map(Err);
        let found = kept.shown.clone().map(Ok).or(refused);
        found.map_or(Answer::NotYet, Answer::Ready)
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
        kept.ranked = Some(shown.clone());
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
