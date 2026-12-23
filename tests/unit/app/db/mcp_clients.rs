use super::*;

#[test]
fn a_page_key_is_live_first_then_the_id() {
    let id = Uuid::now_v7();
    assert!(valid_key(&format!("0.{id}")));
    assert!(valid_key(&format!("1.{id}")));
    for bad in [
        format!("2.{id}"),
        id.to_string(),
        "0.not-a-uuid".to_string(),
        String::new(),
    ] {
        assert!(!valid_key(&bad), "{bad}");
    }
    assert_eq!(parse_key(&format!("1.{id}")), Some((1, id)));
}
