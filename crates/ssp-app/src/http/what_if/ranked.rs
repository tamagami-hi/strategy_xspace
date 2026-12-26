use super::picture::Unit;
use crate::replay::grid::MILLIS;
use crate::replay::whatif::engine::{Of, each_of};
use crate::replay::whatif::installed::Installed;
use crate::replay::whatif::shelf::{Shown, View};
use serde_json::{Value, json};
use ssp_core::whatif::paths::Paths;
use ssp_core::whatif::picture::at_the_money;
use ssp_core::whatif::ranked::{Came, Form, Kept, NotRanked, Ranked, ranked, score};
use ssp_core::whatif::spot::MINUTE;

const FORM: Form = Form::Place;
const PAISE: f64 = 100.0;

pub(super) struct Closest<'a> {
    kept: &'a Shown,
    scored: u64,
    found: Result<(Ranked, Paths), NotRanked>,
    strike: Option<i64>,
}

impl<'a> Closest<'a> {
    pub fn of(view: &'a View) -> Option<Self> {
        let kept = view.kept.as_ref()?;
        let (picture, now) = (&kept.picture, &view.shown.picture.known);
        let minutes = picture.known.second()..=now.second();
        let minutes = minutes.step_by(MINUTE as usize);
        let index: Vec<Option<f64>> = minutes.map(|ends| now.index().at(ends)).collect();
        let came = Came {
            index: &index,
            vix: None,
        };
        let found = ranked(FORM, &Kept::of(&picture.paths, &picture.edges), &came);
        Some(Self {
            found: found.map(|found| {
                let paths = picture.paths.only(&found.first);
                (found, paths)
            }),
            scored: now.second(),
            strike: at_the_money(now).map(|strike| (strike * PAISE).round() as i64),
            kept,
        })
    }

    pub fn told(&self) -> Value {
        let closest = self.found.iter().flat_map(|(found, _)| {
            let first = found.first.iter().enumerate();
            first.map(|(at, path)| {
                json!({"rank": at + 1, "path": path, "score": score(found.away[*path])})
            })
        });
        let missing = match &self.found {
            Ok(_) => json!({}),
            Err(why) => json!({"closest": why.name()}),
        };
        json!({
            "form": FORM.name(),
            "since_ts": self.kept.picture.known.second() * MILLIS,
            "scored_ts": self.scored * MILLIS,
            "passed": null,
            "one_is_near": self.found.as_ref().ok().map(|(found, _)| found.one_is_near()),
            "closest": closest.collect::<Vec<Value>>(),
            "missing": missing,
        })
    }

    pub fn on(&self, installed: &Installed, of: Of, unit: Unit) -> Value {
        let Ok((_, paths)) = &self.found else {
            return Value::Null;
        };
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
