use serde_json::{Value, json};

pub const MILLIS: u64 = 1_000;

pub fn gaps(seconds: &[u64]) -> Vec<(u64, u64)> {
    seconds
        .windows(2)
        .filter(|pair| pair[1] > pair[0] + 1)
        .map(|pair| (pair[0] + 1, pair[1] - 1))
        .collect()
}

pub fn crossed(seconds: &[u64], from: u64, to: u64) -> Vec<(u64, u64)> {
    let start = seconds.partition_point(|second| *second < from);
    let end = seconds.partition_point(|second| *second <= to);
    gaps(&seconds[start..end])
}

pub fn grid_view(seconds: &[u64]) -> Value {
    let spans = gaps(seconds).into_iter();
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

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/grid.rs"]
mod tests;
