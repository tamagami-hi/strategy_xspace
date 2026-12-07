use serde_json::{Value, json};

pub const MILLIS: u64 = 1_000;
const ONE_SECOND: u64 = 1;

pub fn gaps_every(seconds: &[u64], step: u64) -> Vec<(u64, u64)> {
    seconds
        .windows(2)
        .filter(|pair| pair[1] > pair[0] + step)
        .map(|pair| (pair[0] + step, pair[1] - step))
        .collect()
}

pub fn gaps(seconds: &[u64]) -> Vec<(u64, u64)> {
    gaps_every(seconds, ONE_SECOND)
}

pub fn crossed_every(seconds: &[u64], from: u64, to: u64, step: u64) -> Vec<(u64, u64)> {
    let start = seconds.partition_point(|second| *second < from);
    let end = seconds.partition_point(|second| *second <= to);
    gaps_every(&seconds[start..end], step)
}

pub fn crossed(seconds: &[u64], from: u64, to: u64) -> Vec<(u64, u64)> {
    crossed_every(seconds, from, to, ONE_SECOND)
}

fn grid_every(seconds: &[u64], step: u64) -> Value {
    let spans = gaps_every(seconds, step).into_iter();
    let spans: Vec<Value> = spans
        .map(|(from, to)| json!([from * MILLIS, to * MILLIS]))
        .collect();
    json!({
        "first_ts": seconds.first().map(|second| second * MILLIS),
        "last_ts": seconds.last().map(|second| second * MILLIS),
        "seconds": seconds.len(),
        "gaps": spans,
    })
}

pub fn grid_view(seconds: &[u64]) -> Value {
    grid_every(seconds, ONE_SECOND)
}

pub fn candle_grid(seconds: &[u64], step: u64) -> Value {
    let mut grid = grid_every(seconds, step);
    grid["step_seconds"] = json!(step);
    grid
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/grid.rs"]
mod tests;
