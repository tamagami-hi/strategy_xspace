const MOST: usize = 5_000;
const LEAST: usize = 2_000;
const WHOLE_DAY: usize = 375;
const STEP: usize = 100;

pub fn paths_for(minutes_left: usize) -> usize {
    let as_the_time = MOST * minutes_left / WHOLE_DAY;
    (as_the_time / STEP * STEP).clamp(LEAST, MOST)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/how_many.rs"]
mod tests;
