use super::*;

fn open(lower: &[f32], upper: &[f32], halted: usize) -> Value {
    let edges = Edges {
        lower: lower.to_vec(),
        middle: vec![2.0, 2.0],
        upper: upper.to_vec(),
        ..Edges::default()
    };
    Value::Object(open_edges(&edges, halted))
}

#[test]
fn an_edge_with_an_open_stretch_says_by_its_own_name_why() {
    assert_eq!(open(&[1.0, 1.0], &[3.0, 3.0], 7), json!({}));
    let halted = json!({"edges.lower": "halted"});
    assert_eq!(open(&[1.0, f32::NEG_INFINITY], &[3.0, 3.0], 30), halted);
    let unpriced = json!({"edges.upper": "a_path_without_a_price"});
    assert_eq!(open(&[1.0, 1.0], &[f32::NAN, 3.0], 0), unpriced);
}
