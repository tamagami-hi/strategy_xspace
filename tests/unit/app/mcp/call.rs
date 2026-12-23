use super::*;

#[test]
fn a_strategy_document_and_long_arguments_are_logged_as_their_size() {
    let short = json!({"run_id": "r", "limit": 5});
    assert_eq!(logged_arguments(&short), short);
    let spec = json!({"legs": [1, 2, 3]});
    let document = json!({"spec": spec});
    assert_eq!(
        logged_arguments(&document),
        json!({"spec": {"bytes": spec.to_string().len()}})
    );
    let long = json!({"q": "x".repeat(3000)});
    assert_eq!(
        logged_arguments(&long),
        json!({"bytes": long.to_string().len()})
    );
}

#[test]
fn each_failure_has_its_code_and_its_words() {
    let large = CallError::TooLarge {
        bytes: 60_000,
        less: "ask for a shorter date range",
    };
    assert_eq!(large.code(), "too_large");
    let message = large.body()["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        message.contains("60000") && message.contains("49152"),
        "{message}"
    );
    assert!(
        message.ends_with("ask for a shorter date range"),
        "{message}"
    );
    let busy = CallError::Busy(30).body();
    assert_eq!(busy["error"]["code"], "busy");
    assert!(
        busy["error"]["message"]
            .as_str()
            .unwrap()
            .contains("30 seconds")
    );
    assert_eq!(CallError::TimedOut.code(), "timed_out");
    let internal = CallError::Internal(Some("abc".to_string())).body();
    assert_eq!(
        internal,
        json!({"error": {"code": "internal", "request_id": "abc"}})
    );
    let routed = ToolError::Route {
        status: StatusCode::NOT_FOUND,
        body: json!({"error": {"code": "not_found", "message": "no such run"}}),
    };
    assert_eq!(CallError::Tool(routed.clone()).code(), "not_found");
    assert_eq!(
        CallError::Tool(routed).body()["error"]["message"],
        "no such run"
    );
}

#[test]
fn an_answer_over_the_most_is_refused_with_its_size() {
    let refused = sized(
        "x".repeat(MOST_BYTES + 1),
        &crate::mcp::tools::MARKET_STATUS,
    );
    assert_eq!(
        refused,
        Err(CallError::TooLarge {
            bytes: MOST_BYTES + 1,
            less: crate::mcp::tools::MARKET_STATUS.less,
        })
    );
    assert!(sized("x".repeat(MOST_BYTES), &crate::mcp::tools::MARKET_STATUS).is_ok());
}

#[tokio::test]
async fn a_routes_answer_past_eight_mib_is_refused_with_what_to_narrow() {
    const EIGHT_MIB: usize = 8 * 1024 * 1024;
    let tool = &crate::mcp::results::GET_RUN_DAILY;
    let body = |bytes: usize| Body::from(vec![b' '; bytes]);
    assert_eq!(
        read_whole(body(EIGHT_MIB), tool).await.unwrap().len(),
        EIGHT_MIB
    );
    let refused = read_whole(body(EIGHT_MIB + 1), tool).await.unwrap_err();
    assert_eq!(refused.code(), "too_large");
    let shown = refused.body();
    let message = shown["error"]["message"].as_str().unwrap();
    assert!(message.contains("8388608"), "{message}");
    assert!(message.ends_with(tool.less), "{message}");
}
