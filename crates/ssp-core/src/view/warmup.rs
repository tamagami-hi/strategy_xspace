use crate::clock::{Opens, unix_second};
use crate::view::series::PriceSeries;
use crate::view::{Holds, View};
use std::sync::Arc;
use time::macros::time;
use time::{Date, Time};

#[derive(Debug, Default)]
pub struct WarmUp {
    read: Vec<Date>,
    refused: Vec<(Date, String)>,
    shortages: Vec<(usize, usize)>,
}

impl WarmUp {
    pub fn read_days(&self) -> &[Date] {
        &self.read
    }
    pub fn refused(&self) -> &[(Date, String)] {
        &self.refused
    }
    pub fn shortages(&self) -> &[(usize, usize)] {
        &self.shortages
    }
}

pub fn newest_first(dates: impl IntoIterator<Item = Date>, first: Date) -> Vec<Date> {
    let mut dates: Vec<Date> = dates.into_iter().filter(|date| *date < first).collect();
    dates.sort_unstable_by(|a, b| b.cmp(a));
    dates.dedup();
    dates
}

#[derive(Debug)]
pub struct WarmWalk {
    dates: Vec<Date>,
    cutoff: u64,
    report: WarmUp,
}

impl WarmWalk {
    pub fn begin<D: Holds>(view: &mut View<'_, D>, dates: impl IntoIterator<Item = Date>) -> Self {
        let first = view.days.date();
        view.clear_warmup();
        Self {
            dates: newest_first(dates, first),
            cutoff: unix_second(first, time!(00:00)) - 1,
            report: WarmUp {
                shortages: view.warm_shortages(),
                ..WarmUp::default()
            },
        }
    }

    pub fn dates(&self) -> &[Date] {
        &self.dates
    }

    pub fn is_short(&self) -> bool {
        !self.report.shortages.is_empty()
    }

    pub fn take<D>(
        &mut self,
        view: &mut View<'_, Arc<D>>,
        date: Date,
        opened: Result<Arc<D>, String>,
        close: &mut impl FnMut(Date, &PriceSeries) -> Option<Time>,
    ) where
        Arc<D>: Holds,
    {
        if !self.is_short() {
            return;
        }
        let report = &mut self.report;
        report.read.push(date);
        let day = match opened {
            Ok(day) => day,
            Err(error) => {
                report.refused.push((date, error));
                return;
            }
        };
        if day.date() != date {
            report.refused.push((
                date,
                format!("warm-up requested {date}, source opened {}", day.date()),
            ));
            return;
        }
        let mut prior = View::new(day, view.ids);
        let mut tracks = Vec::new();
        for &(id, _) in &report.shortages {
            let track = &view.tracked[id];
            if let Some(reason) = chain_refusal(&track.series, &view.days, &prior.days) {
                report.refused.push((date, reason));
                continue;
            }
            let Some(close) = close(date, &track.series) else {
                report
                    .refused
                    .push((date, format!("no session close for {:?}", track.series)));
                continue;
            };
            let prior_id = prior.track_bars(track.series.clone(), track.timeframe, close, 0);
            tracks.push((id, prior_id));
        }
        prior.advance(self.cutoff);
        for (id, prior_id) in tracks {
            if let Some(bars) = prior.bars(prior_id) {
                view.seed_bars(id, bars);
            }
        }
        drop(prior);
        report.shortages = view.warm_shortages();
    }

    pub fn finish(self) -> WarmUp {
        self.report
    }
}

pub fn warm_up<S: Opens>(
    source: &S,
    dates: impl IntoIterator<Item = Date>,
    view: &mut View<'_, Arc<S::Day>>,
    mut close: impl FnMut(Date, &PriceSeries) -> Option<Time>,
) -> WarmUp
where
    Arc<S::Day>: Holds,
{
    let mut walk = WarmWalk::begin(view, dates);
    for date in walk.dates.clone() {
        if !walk.is_short() {
            break;
        }
        let opened = source.open(date).map(Arc::new);
        walk.take(
            view,
            date,
            opened.map_err(|error| error.to_string()),
            &mut close,
        );
    }
    walk.finish()
}

fn chain_refusal(series: &PriceSeries, active: &impl Holds, prior: &impl Holds) -> Option<String> {
    let on_a_chain = matches!(
        series,
        PriceSeries::ChainSpot | PriceSeries::Option { .. } | PriceSeries::Straddle(_)
    );
    if !on_a_chain {
        return None;
    }
    let Some(active) = active.chain() else {
        return Some(format!("no active INDICES chain for {series:?}"));
    };
    let expected = active.underlying();
    let Some(prior) = prior.chain() else {
        return Some(format!(
            "no INDICES/{} chain for {series:?}",
            expected.name()
        ));
    };
    let found = prior.underlying();
    (expected != found).then(|| {
        format!(
            "mismatched chain for {series:?}: expected INDICES/{}, source opened INDICES/{}",
            expected.name(),
            found.name()
        )
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/warmup.rs"]
mod tests;
