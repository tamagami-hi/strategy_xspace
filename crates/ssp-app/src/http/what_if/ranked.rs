use super::picture::Unit;
use crate::replay::grid::MILLIS;
use crate::replay::whatif::engine::{Of, each_of};
use crate::replay::whatif::installed::Installed;
use crate::replay::whatif::shelf::{Shown, View};
use serde_json::{Value, json};
use ssp_core::whatif::gaps::{Gaps, gaps};
use ssp_core::whatif::paths::Paths;
use ssp_core::whatif::picture::at_the_money;
use ssp_core::whatif::ranked::{Kept, NotRanked};
use ssp_core::whatif::spot::MINUTE;

const FORM: &str = "average_gap";
const PAISE: f64 = 100.0;

fn paise(rupees: f64) -> Option<i64> {
    rupees.is_finite().then(|| (rupees * PAISE).round() as i64)
}

pub(super) struct Closest<'a> {
    kept: &'a Shown,
    scored: u64,
    found: Result<(Gaps, Paths), NotRanked>,
    strike: Option<i64>,
}

impl<'a> Closest<'a> {
    pub fn of(view: &'a View) -> Option<Self> {
        let kept = view.kept.as_ref()?;
        let (picture, now) = (&kept.picture, &view.shown.picture.known);
        let minutes = picture.known.second()..=now.second();
        let minutes = minutes.step_by(MINUTE as usize);
        let index: Vec<Option<f64>> = minutes.map(|ends| now.index().at(ends)).collect();
        let found = gaps(&Kept::of(&picture.paths, &picture.edges), &index);
        Some(Self {
            found: found.map(|found| {
                let first: Vec<usize> = found.closest.iter().map(|one| one.path).collect();
                let paths = picture.paths.only(&first);
                (found, paths)
            }),
            scored: now.second(),
            strike: at_the_money(now).map(|strike| (strike * PAISE).round() as i64),
            kept,
        })
    }

    pub fn told(&self) -> Value {
        let found = self.found.as_ref().ok().map(|(found, _)| found);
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
            "scored_ts": self.scored * MILLIS,
            "passed": null,
            "within_paise": found.and_then(|found| paise(found.within)),
            "close_paths": found.map(|found| found.close),
            "closest": closest.collect::<Vec<Value>>(),
            "missing": missing,
        })
    }

    pub fn on(&self, installed: &Installed, of: Of, unit: Unit) -> Value {
        let Ok((found, paths)) = &self.found else {
            return Value::Null;
        };
        if found.closest.is_empty() {
            return json!([]);
        }
        let of = match (of, self.strike) {
            (Of::AtmStraddle, Some(strike)) => Of::Straddle(strike),
            (of, _) => of,
        };
        let known = &self.kept.picture.known;
        let each = each_of(installed, &self.kept.setting, (known, paths), of);
        each.map_or(Value::Null, |each| {
            let lists = each.iter().map(|values| unit.all(values));
            json!(lists.collect::<Vec<Vec<Option<i64>>>>())
        })
    }
}
