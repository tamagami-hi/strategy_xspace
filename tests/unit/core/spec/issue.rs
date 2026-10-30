use super::*;

#[test]
fn a_path_is_a_json_pointer_with_its_keys_escaped() {
    assert_eq!(Pointer::root().text(), "");
    let path = Pointer::root().key("legs").index(0).key("strike");
    assert_eq!(path.text(), "/legs/0/strike");
    assert_eq!(Pointer::root().key("a/b").key("c~d").text(), "/a~1b/c~0d");
}

#[test]
fn an_issue_carries_its_code_path_and_message_and_warnings_are_named_w() {
    let issue = Issue::new(
        Code::LegId,
        &Pointer::root().key("legs").index(1),
        "named twice",
    );
    assert_eq!(issue.code, "E_LEG_ID");
    assert_eq!(issue.path, "/legs/1");
    assert!(!issue.is_warning());
    let warning = Issue::new(Code::SlippageUnset, &Pointer::root(), "unset");
    assert_eq!(warning.code, "W_SLIPPAGE_UNSET");
    assert!(warning.is_warning());
    let text = serde_json::to_string(&issue).unwrap();
    assert_eq!(
        text,
        r#"{"code":"E_LEG_ID","path":"/legs/1","message":"named twice"}"#
    );
}
