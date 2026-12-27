use super::*;

const TOLD: Parts = Parts {
    changed: Some(700),
    index: 500,
    index_beyond_delta: 40,
    time: -90,
    volatility: Some(200),
    smile: Some(60),
    futures_gap: 20,
    left_over: Some(10),
};

#[test]
fn a_part_that_is_told_lacks_no_reason_and_one_that_is_not_says_why() {
    assert_eq!(lacks(&TOLD), []);
    let settling = Parts {
        volatility: None,
        smile: None,
        ..TOLD
    };
    let within_time = [
        ("why.volatility", "one_with_time"),
        ("why.smile", "one_with_time"),
    ];
    assert_eq!(lacks(&settling), within_time);
    let unpriced = Parts {
        changed: None,
        left_over: None,
        ..TOLD
    };
    let untraded = [("why.to", "not_traded"), ("why.left_over", "not_traded")];
    assert_eq!(lacks(&unpriced), untraded);
}
