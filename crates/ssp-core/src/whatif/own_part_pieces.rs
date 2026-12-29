use crate::whatif::behind::Behind;
use crate::whatif::fades::{BEND, SMALL, Small, Stood, TILT};
use crate::whatif::growth::Growth;
use crate::whatif::judging::Start;
use crate::whatif::own_part::{Among, AtAnEnd, MIDDLE, told};
use crate::whatif::own_part_spells::at_the_shares;
use crate::whatif::paths::growth_of;
use crate::whatif::played::PlayedDay;
use crate::whatif::price::{PathAt, Pricer};
use crate::whatif::smiles::small_all_day;
use crate::whatif::then::Then;
use serde_json::{Map, Value, json};

pub const FAR: [(&str, f64); 2] = [("two_places_below", -2.0), ("two_places_above", 2.0)];
pub const PIECES: [&str; 4] = [
    "by_the_height_alone",
    "by_the_height_and_the_tilt",
    "by_the_height_and_the_bend",
    "by_the_height_as_one_shift",
];
pub const SMALL_MOVES: [&str; SMALL] = ["the_forward_s_gap", "the_tilt", "the_bend"];
const SHIFT: usize = PIECES.len() - 1;
const KEPT: [&[usize]; SHIFT] = [&[], &[TILT], &[BEND]];

pub type Pieces = [[Option<Among>; PIECES.len()]; FAR.len()];

fn with_only(stand: PathAt, kept: &[usize]) -> PathAt {
    let small = std::array::from_fn(|of| match kept.contains(&of) {
        true => stand.small[of],
        false => 0.0,
    });
    PathAt { small, ..stand }
}

pub fn pieces(
    [drawn, alone, there]: [&Pricer<'_>; 3],
    (minute, paths): (usize, usize),
    height: f64,
    real: impl Fn(f64) -> Option<f64>,
) -> Pieces {
    let at = |of: &Pricer<'_>, (path, x): (usize, f64), kept: &[usize]| {
        of.at_place(x, &with_only(of.path_at(path, minute), kept), minute)
    };
    FAR.map(|(_, place)| {
        let x = place * height;
        std::array::from_fn(|piece| {
            let kept = KEPT.get(piece).copied().unwrap_or_default();
            let came = (real(x)? / at(there, (0, x), kept)).ln();
            let own = |path: usize| {
                let ruled = at(alone, (path, x), kept);
                let own = match piece == SHIFT {
                    true => ruled + at(drawn, (path, 0.0), kept) - at(alone, (path, 0.0), kept),
                    false => at(drawn, (path, x), kept),
                };
                ((own / ruled).ln(), 1.0)
            };
            Among::of((0..paths).map(own), came)
        })
    })
}

pub struct SmallMoves {
    real: Stood,
    from: usize,
    growth: Option<Growth>,
}

fn since(stood: &Stood, (from, until): (usize, usize)) -> Small {
    let [then, now] = [from, until].map(|at| stood.off(at, from));
    std::array::from_fn(|of| now[of] - then[of])
}

impl SmallMoves {
    pub fn of<D: PlayedDay>(start: &Start<'_, D>) -> Option<Self> {
        let from = start.paths.from;
        let growth = growth_of(start.known, start.behind, start.dialled, from)?;
        let day = small_all_day(start.day, start.read.timed());
        Some(Self {
            real: Stood::of(start.behind.small_of(&day, growth.as_ref())),
            from,
            growth,
        })
    }

    pub fn of_a_lender(&self, behind: &Behind, then: &Then, until: usize) -> Small {
        since(
            &behind.stood(then, self.growth.as_ref()),
            (self.from, until),
        )
    }

    pub fn beside<D>(
        &self,
        start: &Start<'_, D>,
        minute: usize,
        among: &[usize],
    ) -> [Option<Among>; SMALL] {
        let real = since(&self.real, (self.from, self.from + minute));
        std::array::from_fn(|of| {
            let own = |path: &usize| (start.paths.small(*path, minute)[of], 1.0);
            let read = !self.real.is_never_read(of);
            let among = || Among::of(among.iter().map(own), real[of]);
            read.then(among)?
        })
    }
}

pub fn pieces_told(ends: &[&AtAnEnd]) -> impl Iterator<Item = (String, Value)> {
    let places = FAR.iter().enumerate();
    places.flat_map(move |(place, (far, _))| {
        PIECES.iter().enumerate().map(move |(piece, name)| {
            let held = ends.iter().filter_map(|end| end.pieces[place][piece]);
            let told = told(&held.collect::<Vec<Among>>());
            (format!("paths_{far}_{name}"), told)
        })
    })
}

pub fn small_moves_told(ends: &[&AtAnEnd]) -> Value {
    let middle = |values: Vec<f64>| {
        let values: Vec<(f64, f64)> = values.into_iter().map(|value| (value, 1.0)).collect();
        (!values.is_empty()).then(|| at_the_shares(values, [0.5])[0])
    };
    let each = SMALL_MOVES.iter().enumerate().map(|(of, name)| {
        let held: Vec<Among> = ends.iter().filter_map(|end| end.small[of]).collect();
        let real = held.iter().map(|day| (day.real - day.at[MIDDLE]).abs());
        let mut found = told(&held);
        found["middle_distance"] = json!({
            "real": middle(real.collect()),
            "lent": middle(held.iter().map(|day| day.apart).collect()),
        });
        ((*name).to_string(), found)
    });
    Value::Object(each.collect::<Map<String, Value>>())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/own_part_pieces.rs"]
mod tests;
