use super::candle::CandleRun;
use super::candle_run::{TrialRan, finished};
use super::candle_trials::Told;
use super::candle_walk::CandleWalk;
use super::days::Wave;
use super::input::{Extras, Progress, RunError, RunInput, RunSummary};
use super::purge::{Settled, settled};
use super::run::applied;
use super::threads::{caught, each};
use super::trials::{Trial, TrialProgress};
use crate::spec::document::Document;
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub(super) type Groups<K> = Vec<(K, Vec<usize>)>;

#[derive(Clone, Copy)]
pub(super) struct Walking<'a> {
    pub(super) input: &'a RunInput<'a>,
    pub(super) candles: &'a CandleRun<'a>,
    pub(super) extras: &'a Extras<'a>,
    pub(super) threads: usize,
    pub(super) stop: &'a AtomicBool,
}

struct Member<'m> {
    place: usize,
    document: &'m Document,
    given: &'m Document,
    folder: &'m Path,
}

type Heard<'h> = (
    &'h mut dyn FnMut(&Progress, usize),
    &'h mut dyn FnMut(usize, RunSummary),
);

struct Finishing<'m> {
    member: &'m Member<'m>,
    ran: Option<TrialRan>,
    dropped: Option<usize>,
    summary: Option<Result<RunSummary, RunError>>,
}

pub(super) fn grouped_by<K: PartialEq>(
    documents: &[Document],
    key_of: impl Fn(&Document) -> Result<K, RunError>,
) -> Result<Groups<K>, RunError> {
    let mut groups: Groups<K> = Vec::new();
    for (place, document) in documents.iter().enumerate() {
        let key = key_of(&applied(document))?;
        match groups.iter_mut().find(|(held, _)| *held == key) {
            Some((_, places)) => places.push(place),
            None => groups.push((key, vec![place])),
        }
    }
    Ok(groups)
}

fn walk_group(
    walking: &Walking<'_>,
    prepare: impl FnOnce(&[Document]) -> Result<CandleWalk, RunError>,
    members: (&[Member<'_>], Option<usize>),
    heard: Heard<'_>,
) -> Result<(), RunError> {
    caught(|| walk_waves(walking, prepare, members, heard))
}

fn walk_waves(
    walking: &Walking<'_>,
    prepare: impl FnOnce(&[Document]) -> Result<CandleWalk, RunError>,
    (members, embargo): (&[Member<'_>], Option<usize>),
    (heard_day, heard_done): Heard<'_>,
) -> Result<(), RunError> {
    let Walking {
        input,
        candles,
        extras,
        threads,
        stop,
    } = *walking;
    let applied: Vec<Document> = members
        .iter()
        .map(|member| applied(member.document))
        .collect();
    let walk = prepare(&applied)?;
    let size = walk.wave_size(members.len(), threads);
    for (wave_members, wave_applied) in members.chunks(size).zip(applied.chunks(size)) {
        let entries_end = vec![None; wave_members.len()];
        let wave = walk.wave(extras, (wave_applied, &entries_end), threads);
        let running = wave_members.len();
        let results = walk.walked(input, &wave, &mut |day| heard_day(day, running), stop)?;
        walk.unread()?;
        let mut rewalk = |shorter: &Wave<'_>| walk.walked(input, shorter, &mut |_| {}, stop);
        let results = settled(&wave, results, embargo, &mut rewalk)?;
        let surveyed = walk.surveyed();
        let mut finishing: Vec<Finishing<'_>> = wave_members
            .iter()
            .zip(wave_applied)
            .zip(results)
            .map(|((member, applied), settled)| {
                let Settled { simulated, dropped } = settled;
                Finishing {
                    member,
                    ran: Some(TrialRan {
                        document: member.document.clone(),
                        applied: applied.clone(),
                        simulated,
                        daily: walk.label(applied),
                    }),
                    dropped,
                    summary: None,
                }
            })
            .collect();
        each(&mut finishing, threads, |bundle| {
            let one = RunInput {
                document: bundle.member.given,
                folder: bundle.member.folder,
                ..*input
            };
            let rates = extras.risk_free_rates;
            let shared = (&walk.source, surveyed.as_ref().unwrap_or(&walk.survey));
            let ended = (bundle.dropped, walk.prefer());
            bundle.summary = bundle
                .ran
                .take()
                .map(|ran| finished(&one, candles, rates, shared, ran, ended));
            Ok(())
        })?;
        let mut first = None;
        for bundle in finishing {
            match bundle.summary {
                Some(Ok(summary)) => heard_done(bundle.member.place, summary),
                Some(Err(error)) => {
                    first.get_or_insert(error);
                }
                None => {}
            }
        }
        if let Some(error) = first {
            return Err(error);
        }
    }
    Ok(())
}

pub(super) fn walk_trials<K>(
    walking: &Walking<'_>,
    (documents, trials): (&[Document], &[Trial<'_>]),
    groups: Groups<K>,
    prepare: impl Fn(K, &[Document]) -> Result<CandleWalk, RunError>,
    (progress, done): Told<'_>,
) -> Result<(), RunError> {
    let total = trials.len();
    let finished = Cell::new(0);
    let days = Cell::new((0, 0));
    let progress = RefCell::new(progress);
    let told = |running: usize| {
        let (days_done, days_total) = days.get();
        (progress.borrow_mut())(&TrialProgress {
            trials_done: finished.get(),
            trials_running: running,
            trials_total: total,
            days_done,
            days_total,
        });
    };
    for (key, places) in groups {
        let members: Vec<Member<'_>> = places
            .iter()
            .filter_map(|place| {
                let (document, trial) = (documents.get(*place)?, trials.get(*place)?);
                Some(Member {
                    place: *place,
                    document,
                    given: document,
                    folder: trial.folder,
                })
            })
            .collect();
        let mut heard_day = |day: &Progress, running: usize| {
            days.set((day.days_done, day.days_total));
            told(running);
        };
        let mut heard_done = |place: usize, summary: RunSummary| {
            finished.set(finished.get() + 1);
            done(place, &summary);
            told(0);
        };
        walk_group(
            walking,
            |applied| prepare(key, applied),
            (&members, walking.extras.embargo),
            (&mut heard_day, &mut heard_done),
        )?;
    }
    Ok(())
}

pub(super) fn walk_alone(
    walking: &Walking<'_>,
    document: &Document,
    prepare: impl FnOnce(&[Document]) -> Result<CandleWalk, RunError>,
    progress: &mut dyn FnMut(&Progress),
) -> Result<RunSummary, RunError> {
    let member = Member {
        place: 0,
        document,
        given: walking.input.document,
        folder: walking.input.folder,
    };
    let mut summary = None;
    walk_group(
        walking,
        prepare,
        (std::slice::from_ref(&member), None),
        (&mut |day, _| progress(day), &mut |_, ran| {
            summary = Some(ran)
        }),
    )?;
    summary.ok_or_else(|| RunError::Unsupported("a run on candles wrote no summary".into()))
}
