use crate::whatif::behind::Behind;
use crate::whatif::cloud::{Columns, Edges, edges};
use crate::whatif::given::{Bend, HOUR, Learnt, Refused, given};
use crate::whatif::known::Known;
use crate::whatif::mover::Mover;
use crate::whatif::paths::Paths;

#[derive(Debug, Clone, PartialEq)]
pub struct HourAsked {
    pub usual_hours: f64,
    pub own_weight: f64,
    pub paths: usize,
    pub levels: Edges,
    pub without: Edges,
}

pub fn hour_asked(
    around: (&Known, &Behind),
    drawn: &Paths,
    asked: (&Mover, Option<&Learnt>),
    moved: f64,
) -> Result<HourAsked, Refused> {
    let found = given(around, drawn, asked, moved)?;
    let paths = found.wanted.len();
    let bend = Bend {
        drawn,
        given: &found,
    };
    let mut levels = Vec::with_capacity((HOUR + 1) * paths);
    for minute in 0..=HOUR {
        let level = |path: usize| bend.level(path, minute).unwrap_or(f64::NAN) as f32;
        levels.extend((0..paths).map(level));
    }
    let after = drawn.spot(HOUR);
    let without: Vec<f32> = found.wanted.iter().map(|path| after[*path]).collect();
    Ok(HourAsked {
        usual_hours: found.usual_hours,
        own_weight: found.own_weight,
        paths,
        levels: edges(&Columns::of(paths, &levels)),
        without: edges(&Columns::of(paths, &without)),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/share_asked.rs"]
mod tests;
