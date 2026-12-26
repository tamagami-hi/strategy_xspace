use super::*;

#[test]
fn three_equations_are_solved_whatever_their_order() {
    let rows = vec![
        vec![0.0, 2.0, 1.0, 7.0],
        vec![1.0, 0.0, -1.0, -2.0],
        vec![3.0, 1.0, 0.0, 5.0],
    ];
    let mut turned = rows.clone();
    turned.reverse();
    for rows in [rows, turned] {
        let found = solved(rows).unwrap();
        for (found, told) in found.into_iter().zip([1.0, 2.0, 3.0]) {
            assert!((found - told).abs() < 1e-12, "{found} for {told}");
        }
    }
}

#[test]
fn equations_that_say_the_same_twice_have_no_answer() {
    assert_eq!(solved(vec![vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 6.0]]), None);
}
