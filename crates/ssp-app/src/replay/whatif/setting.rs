use crate::replay::whatif::added::AddedLine;
use crate::replay::whatif::engine::{Charted, Of, Picture};
use ssp_core::whatif::known::Known;
use ssp_core::whatif::start::Start;
use std::collections::BTreeMap;
use std::sync::Arc;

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
