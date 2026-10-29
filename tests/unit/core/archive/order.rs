use super::*;

fn at(segment: usize, entry: usize, timestamp_ms: u64, sequence: u64) -> FrameRef {
    FrameRef {
        segment,
        entry,
        timestamp_ms,
        sequence,
    }
}

fn kept(merged: &Merged) -> Vec<(usize, usize)> {
    merged.kept.iter().map(|f| (f.segment, f.entry)).collect()
}

#[test]
fn frames_come_out_stably_sorted_by_their_timestamp() {
    let merged = merge(vec![
        at(0, 0, 3_100, 0),
        at(0, 1, 1_100, 1),
        at(0, 2, 2_100, 2),
    ]);
    assert_eq!(kept(&merged), [(0, 1), (0, 2), (0, 0)]);
    assert_eq!(merged.duplicates, 0);
}

#[test]
fn the_last_frame_of_a_second_is_kept() {
    let merged = merge(vec![
        at(0, 0, 1_200, 0),
        at(0, 1, 1_700, 1),
        at(0, 2, 2_000, 2),
        at(0, 3, 1_999, 3),
    ]);
    assert_eq!(kept(&merged), [(0, 3), (0, 2)]);
    assert_eq!(merged.duplicates, 2);
}

#[test]
fn at_an_equal_millisecond_the_later_frame_wins_and_across_segments_the_later_segments() {
    let merged = merge(vec![at(0, 0, 2_300, 3), at(0, 1, 2_300, 4)]);
    assert_eq!(kept(&merged), [(0, 1)]);
    let across = merge(vec![
        at(0, 0, 1_300, 0),
        at(0, 1, 3_300, 1),
        at(1, 0, 3_300, 0),
        at(1, 1, 4_300, 1),
    ]);
    assert_eq!(kept(&across), [(0, 0), (1, 0), (1, 1)]);
    assert_eq!(across.duplicates, 1);
}

#[test]
fn a_sequence_reset_never_reorders() {
    let merged = merge(vec![
        at(0, 0, 5_000, 9),
        at(0, 1, 5_000, 0),
        at(0, 2, 4_000, 0),
    ]);
    assert_eq!(kept(&merged), [(0, 2), (0, 1)]);
    assert_eq!(merged.kept[1].sequence, 0);
}

#[test]
fn the_kept_seconds_strictly_ascend_and_the_rest_are_duplicates() {
    let frames: Vec<FrameRef> = (0..200u64)
        .map(|k| {
            at(
                0,
                k as usize,
                1_000 * ((k * 37) % 50) + (k * 13) % 1_000,
                k % 7,
            )
        })
        .collect();
    let merged = merge(frames);
    let seconds: Vec<u64> = merged.kept.iter().map(FrameRef::second).collect();
    assert!(seconds.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(seconds.len(), 50);
    assert_eq!(merged.duplicates, 150);
}

#[test]
fn nothing_merges_to_nothing() {
    assert_eq!(merge(Vec::new()), Merged::default());
}
