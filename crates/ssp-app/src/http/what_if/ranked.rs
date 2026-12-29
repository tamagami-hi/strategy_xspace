use super::picture::Unit;
use crate::replay::grid::MILLIS;
use crate::replay::whatif::engine::{Of, each_of};
use crate::replay::whatif::installed::Installed;
use crate::replay::whatif::onward::onward_from;
use crate::replay::whatif::shelf::{Shown, View};
use serde_json::{Value, json};
use ssp_core::whatif::gaps::{Gaps, gaps};
use ssp_core::whatif::known::Known;
use ssp_core::whatif::paths::Paths;
use ssp_core::whatif::ranked::{Kept, NotRanked};
use ssp_core::whatif::spot::MINUTE;

const FORM: &str = "average_gap";
const PAISE: f64 = 100.0;

fn paise(rupees: f64) -> Option<i64> {
    rupees.is_finite().then(|| (rupees * PAISE).round() as i64)
}

pub(super) struct Closest<'a> {
    kept: &'a Shown,
    now: &'a Known,
    found: Result<Gaps, NotRanked>,
    onward: Option<Paths>,
}

impl<'a> Closest<'a> {
    pub fn of(installed: &Installed, view: &'a View) -> Option<Self> {
        let kept = view.kept.as_ref()?;
        let (picture, now) = (&kept.picture, &view.shown.picture.known);
        let minutes = picture.known.second()..=now.second();
        let minutes = minutes.step_by(MINUTE as usize);
        let index: Vec<Option<f64>> = minutes.map(|ends| now.index().at(ends)).collect();
        let paths = &picture.paths;
        let first_days = &paths.runs.first()?.taken;
        let found = gaps(&Kept::of(paths, &picture.edges), first_days, &index);
        let first = found.iter().flat_map(|found| &found.closest);
        let first: Vec<usize> = first.map(|one| one.path).collect();
        Some(Self {
            onward: onward_from(installed, &kept.setting, now, (paths, &first)),
            found,
            now,
            kept,
        })
    }

    pub fn told(&self) -> Value {
        let found = self.found.as_ref().ok();
        let closest = found.into_iter().flat_map(|found| {
            let ranks = found.closest.iter().enumerate();
            ranks.map(|(at, one)| {
                json!({
                    "rank": at + 1,
                    "path": one.path,
                    "average_gap_paise": paise(one.average),
                    "largest_gap_paise": paise(one.largest),
                    "now_paise": paise(one.now),
                })
            })
        });
        let missing = match &self.found {
            Ok(_) => json!({}),
            Err(why) => json!({"closest": why.name()}),
        };
        json!({
            "form": FORM,
            "since_ts": self.kept.picture.known.second() * MILLIS,
            "scored_ts": self.now.second() * MILLIS,
            "passed": null,
            "within_paise": found.and_then(|found| paise(found.within)),
            "close_paths": found.map(|found| found.close),
            "closest": closest.collect::<Vec<Value>>(),
            "missing": missing,
        })
    }

    pub fn on(&self, installed: &Installed, of: Of, unit: Unit) -> Value {
        let is_empty = |found: &Gaps| found.closest.is_empty();
        if self.found.as_ref().is_ok_and(is_empty) {
            return json!([]);
        }
        let Some(paths) = &self.onward else {
            return Value::Null;
        };
        let each = each_of(installed, &self.kept.setting, (self.now, paths), of);
        each.map_or(Value::Null, |each| {
            let lists = each.iter().map(|values| unit.all(values));
            json!(lists.collect::<Vec<Vec<Option<i64>>>>())
        })
    }
}
