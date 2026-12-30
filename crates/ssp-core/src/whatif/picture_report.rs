use crate::archive::chain::columns::Side;
use crate::whatif::behind::Behind;
use crate::whatif::cloud::Edges;
use crate::whatif::errors::Dialled;
use crate::whatif::fades::{BEND, GAP, TILT};
use crate::whatif::known::Known;
use crate::whatif::lines::{Reached, Row};
use crate::whatif::past::minute_of;
use crate::whatif::peak::Peaks;
use crate::whatif::picture::{Drawn, LINES, Picture};
use crate::whatif::picture_peak::told_peak;
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::MINUTE;
use serde_json::{Map, Value, json};

pub const NOT_TESTED: &str = "not tested yet";
pub(super) const NOT_IN_IT: [&str; 2] = [
    "prices are middles, without a spread",
    "no line is added to the three",
];
const HALTED: &str = "halted";
pub(super) const HOUR: usize = 60;
pub(super) const SOON: usize = 15;

pub struct Told<'a, D> {
    pub known: &'a Known,
    pub behind: &'a Behind,
    pub dialled: &'a dyn Dialled,
    pub picture: &'a Picture,
    pub day: &'a D,
}

pub(super) fn rounded(value: f64) -> Option<f64> {
    value.is_finite().then(|| (value * 100.0).round() / 100.0)
}

fn every(values: &[f32]) -> Vec<Option<f64>> {
    let values = values.iter();
    values.map(|value| rounded(f64::from(*value))).collect()
}

pub(super) fn side_name(side: Side) -> &'static str {
    match side {
        Side::Call => "call",
        Side::Put => "put",
    }
}

pub(super) fn shown(value: Option<f64>) -> String {
    value.map_or("-".to_string(), |value| format!("{value:.2}"))
}

fn within(edges: &Edges) -> Map<String, Value> {
    let named = [
        ("lower", &edges.lower),
        ("middle", &edges.middle),
        ("upper", &edges.upper),
    ];
    let named = named.map(|(name, values)| (name.to_string(), json!(every(values))));
    named.into_iter().collect()
}

impl<D: PlayedDay> Told<'_, D> {
    pub(super) fn from(&self) -> usize {
        self.picture.paths.from
    }

    pub(super) fn ends(&self, minute: usize) -> u64 {
        self.known.hours().open + (self.from() + minute) as u64 * MINUTE
    }

    pub(super) fn clock(&self, minute: usize) -> String {
        self.clock_at(self.ends(minute))
    }

    pub(super) fn clock_at(&self, second: u64) -> String {
        let minute = minute_of(self.known.date(), second);
        format!("{:02}:{:02}", minute / 60, minute % 60)
    }

    pub(super) fn marks(&self) -> Vec<usize> {
        let last = self.picture.paths.minutes() - 1;
        let mut marks = vec![SOON.min(last), HOUR.min(last), last];
        marks.dedup();
        marks
    }

    fn reached(&self, reached: Reached) -> Value {
        json!({
            "level": rounded(f64::from(reached.level)),
            "at": self.clock(reached.minute),
        })
    }

    fn row(&self, row: &Row) -> Value {
        json!({
            "start": rounded(f64::from(row.start)),
            "close": rounded(f64::from(row.close)),
            "lowest": self.reached(row.lowest),
            "highest": self.reached(row.highest),
            "largest_move_within_an_hour": rounded(f64::from(row.within_an_hour)),
            "trading_stopped_at": row.ended.map(|at| self.clock(at)),
        })
    }

    fn option(&self, drawn: &Drawn, peaks: &Peaks<'_>) -> Value {
        let Drawn { contract, .. } = drawn;
        let columns = drawn.priced.columns();
        let mut told = Map::new();
        told.insert("side".to_string(), json!(side_name(contract.side)));
        told.insert("strike".to_string(), json!(contract.strike));
        told.insert("last_traded".to_string(), json!(drawn.last));
        told.insert("now".to_string(), self.now(drawn));
        told.insert("peak".to_string(), told_peak(peaks.of(&[*contract])));
        told.extend(within(&drawn.edges));
        told.insert("mean".to_string(), json!(every(&drawn.means)));
        let lines = LINES.iter().zip(&self.picture.lines);
        let along = lines.map(|(name, line)| {
            let price = every(&columns.path(line.path));
            (name.to_string(), json!(price))
        });
        let along: Map<String, Value> = along.collect();
        told.insert("along_the_lines".to_string(), json!(along));
        let beyond = json!(drawn.priced.beyond);
        told.insert("beyond_the_last_traded_strike".to_string(), beyond);
        let from = drawn.beyond_from.map(|at| self.clock(at));
        told.insert("beyond_it_on_half_the_paths_from".to_string(), json!(from));
        told.insert("without_a_price".to_string(), json!(drawn.priced.unpriced));
        let reason = match (drawn.priced.unpriced, self.picture.paths.halted) {
            (0, 0) => None,
            (0, _) => Some(HALTED),
            _ => Some("a_path_without_a_price"),
        };
        let missing = reason.map(|reason| json!({"mean": reason}));
        told.insert("missing".to_string(), missing.unwrap_or(json!({})));
        let real = self.marks().into_iter().map(|minute| {
            let price = self.real(drawn, minute);
            (self.clock(minute), json!(price))
        });
        let real: Map<String, Value> = real.collect();
        told.insert("what_came".to_string(), json!(real));
        Value::Object(told)
    }

    fn missing(&self) -> Map<String, Value> {
        let picture = self.picture;
        let turns = picture.turns.as_ref().err().map(|reason| reason.name());
        let of = |known: bool| (!known).then_some(HALTED);
        let edges = &picture.edges;
        let inside = [&edges.lower, &edges.middle, &edges.upper];
        let inside = inside
            .iter()
            .all(|edge| edge.iter().all(|level| !level.is_nan()));
        let named = [
            ("days_that_turn", turns),
            ("index_among_the_paths", of(inside)),
        ];
        let named = named
            .into_iter()
            .filter_map(|(name, reason)| Some((name.to_string(), json!(reason?))));
        named.collect()
    }

    pub(super) fn real(&self, drawn: &Drawn, minute: usize) -> Option<f64> {
        let prices = self
            .day
            .traded(self.known.hours().open, self.ends(minute))?;
        prices.price(drawn.contract.side, drawn.contract.strike)
    }

    pub fn json(&self) -> Value {
        let (known, picture) = (self.known, self.picture);
        let minutes = 0..picture.paths.minutes();
        let lines = LINES.iter().zip(&picture.lines).map(|(name, line)| {
            json!({
                "name": name,
                "index": every(&picture.paths.spots().path(line.path)),
                "table": self.row(&line.index),
                "straddle": line.straddle.map(|row| self.row(&row)),
            })
        });
        let runs = picture.paths.runs.iter().map(|drawn| {
            json!({
                "from": self.clock(drawn.run.from - self.from()),
                "to": self.clock(drawn.run.to - self.from()),
                "past_days": drawn.days,
            })
        });
        let left_out = self.behind.left_out.iter();
        let left_out = left_out.map(|(date, reason)| (date.to_string(), json!(reason)));
        let halve = picture.paths.halve_after();
        let peaks = self.peaks();
        let options = picture.options.iter();
        let options = options.map(|drawn| self.option(drawn, &peaks));
        let straddle = self.straddle().map(|legs| told_peak(peaks.of(&legs)));
        let came = minutes.clone().map(|at| self.day.closes(self.ends(at)));
        json!({
            "status": NOT_TESTED,
            "day": known.date().to_string(),
            "expiry": known.day().expiry.to_string(),
            "days_left": known.day().days_left,
            "minute": self.clock(0),
            "index": rounded(known.cut().moment.index),
            "forward": rounded(known.cut().forward),
            "india_vix": known.india_vix(),
            "india_vix_is": match known.vix_is_steady() {
                true => "this minute's",
                false => "the evening's before",
            },
            "index_minutes_missing": known.minutes_missing(),
            "volatility_at_the_money": known.cut().height,
            "at_the_money": picture.strike,
            "paths": picture.paths.count,
            "seed": picture.dice.seed,
            "runs": runs.collect::<Vec<Value>>(),
            "knows_the_week_before": self.behind.knows_lately(),
            "past_days_alike": self.behind.alike().len(),
            "past_days_left_out": left_out.collect::<Map<String, Value>>(),
            "form": {
                "run_minutes": self.behind.form.run,
                "remembers": self.behind.form.remembers,
                "one_size": self.behind.form.one_size,
                "every_day": self.behind.form.every_day,
                "like": self.behind.form.like,
                "whole": self.behind.form.whole,
                "like_smile": self.behind.form.like_smile,
                "own_clock": self.behind.form.own_clock,
                "like_morning": self.behind.form.like_morning,
                "chosen": false,
            },
            "not_in_it": NOT_IN_IT,
            "small_moves_halve_after_minutes": {
                "gap": rounded(halve[GAP]),
                "tilt": rounded(halve[TILT]),
                "bend": rounded(halve[BEND]),
            },
            "minutes": minutes.map(|at| self.clock(at)).collect::<Vec<String>>(),
            "index_among_the_paths": within(&picture.edges),
            "lines": lines.collect::<Vec<Value>>(),
            "options": options.collect::<Vec<Value>>(),
            "peak_of_the_straddle": straddle,
            "days_that_turn": picture.turns.as_ref().ok().map(|turns| self.turns(turns)),
            "halted": {
                "paths": picture.paths.halted,
                "from": picture.paths.first_halt().map(|at| self.clock(at)),
            },
            "missing": self.missing(),
            "what_came": came.map(|closes| closes.index).collect::<Vec<Option<f64>>>(),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/picture_report.rs"]
mod tests;
