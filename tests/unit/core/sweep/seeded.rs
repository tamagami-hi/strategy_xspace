use super::super::fixture::sweep;
use super::*;
use serde_json::Value;

fn stream() -> Value {
    sweep()["stream"].clone()
}

#[test]
fn the_published_stream_comes_out() {
    let found = stream();
    let seed = found["published_seed"].as_u64().expect("a seed");
    let mut seeded = SplitMix64::new(seed);
    for wanted in found["published_stream"].as_array().expect("a stream") {
        let wanted: u64 = wanted.as_str().expect("text").parse().expect("a number");
        assert_eq!(seeded.next_u64(), wanted);
    }
}

#[test]
fn a_bounded_draw_matches_the_python_walk() {
    let found = stream();
    let mut seeded = SplitMix64::new(found["below_seed"].as_u64().expect("a seed"));
    for row in found["below"].as_array().expect("rows") {
        let bound = row[0].as_u64().expect("a bound");
        assert_eq!(seeded.below(bound), row[1].as_u64().expect("a draw"));
    }
}

#[test]
fn a_bound_of_one_is_always_zero() {
    let mut seeded = SplitMix64::new(7);
    assert!((0..100).all(|_| seeded.below(1) == 0));
}

#[test]
fn every_value_below_a_bound_turns_up_about_equally() {
    let mut seeded = SplitMix64::new(99);
    let mut counts = [0u32; 5];
    for _ in 0..50_000 {
        counts[seeded.below(5) as usize] += 1;
    }
    assert!(counts.iter().all(|count| (9_500..10_500).contains(count)));
}
