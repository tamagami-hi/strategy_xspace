use crate::whatif::fades::SMALL;
use crate::whatif::own_part::{Among, AtAnEnd, PLACES, told};
use crate::whatif::own_part_pieces::SMALL_MOVES;
use crate::whatif::paths::Paths;
use serde_json::{Map, Value};

pub const THEIR_SIDE: &str = "paths_on_the_day_s_side";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct OnTheSide {
    pub places: [Option<Among>; PLACES.len()],
    pub small: [Option<Among>; SMALL],
}

pub fn on_the_side(paths: &Paths, minute: usize, went: f64) -> Vec<usize> {
    let [start, end] = [0, minute].map(|at| paths.spot(at));
    let moved = |path: usize| f64::from(end[path]) - f64::from(start[path]);
    let paths = 0..paths.count;
    paths.filter(|path| moved(*path) * went > 0.0).collect()
}

pub fn side_told(ends: &[&AtAnEnd]) -> Value {
    let among = |of: &dyn Fn(&OnTheSide) -> Option<Among>| {
        let held = ends.iter().filter_map(|end| of(&end.on_the_side));
        told(&held.collect::<Vec<Among>>())
    };
    let places = PLACES.iter().enumerate();
    let places = places.map(|(at, (name, _))| {
        let name = format!("paths_{name}");
        (name, among(&|side: &OnTheSide| side.places[at]))
    });
    let small = SMALL_MOVES.iter().enumerate();
    let small = small.map(|(of, name)| {
        let told = among(&|side: &OnTheSide| side.small[of]);
        ((*name).to_string(), told)
    });
    Value::Object(places.chain(small).collect::<Map<String, Value>>())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/own_part_side.rs"]
mod tests;
