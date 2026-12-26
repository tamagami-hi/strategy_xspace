use super::*;

#[test]
fn what_a_rule_tells_moves_in_a_straight_line_with_its_answer_and_grows_as_a_whole() {
    let told = Told {
        level: 0.5,
        by: 0.25,
        along: 2.0,
        grown: 4.0,
    };
    let answers = [-1.0, 0.0, 0.5, 1.0, 3.0];
    assert_eq!(
        answers.map(|answer| told.at(answer)),
        [0.0, 2.0, 3.0, 4.0, 8.0]
    );
}
