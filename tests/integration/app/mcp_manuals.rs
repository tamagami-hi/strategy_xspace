use crate::mcp::{answer, connect_as, reader, refusal};
use reqwest::Method;
use serde_json::json;
use ssp_app::mcp::instructions::INSTRUCTIONS;

#[tokio::test]
async fn the_server_says_what_it_is_and_reads_its_manuals_and_schema() {
    let app = crate::app::TestApp::start().await;
    let (ann, _) = reader(&app, "ann").await;
    let client = connect_as(&app, "ann", "ann.access").await;
    let info = client.peer_info().unwrap();
    assert_eq!(info.instructions.as_deref(), Some(INSTRUCTIONS));
    let listed = answer(&client, "read_manual", json!({"manual": "strategies"})).await;
    let heading = listed["sections"][0]["heading"]
        .as_str()
        .unwrap()
        .to_string();
    let read = answer(
        &client,
        "read_manual",
        json!({"manual": "strategies", "section": heading}),
    )
    .await;
    assert!(
        read["text"]
            .as_str()
            .unwrap()
            .starts_with(&format!("## {heading}"))
    );
    let wrong = refusal(&client, "read_manual", json!({"manual": "nothing"})).await;
    assert_eq!(wrong["error"]["code"], "bad_arguments");
    assert!(
        wrong["error"]["message"]
            .as_str()
            .unwrap()
            .contains("feed-api")
    );
    let route = app
        .call(Method::GET, "/api/v1/strategies/schema", &ann, None)
        .await;
    assert_eq!(route.status, 200, "{}", route.text);
    assert_eq!(
        answer(&client, "get_strategy_schema", json!({})).await,
        route.body
    );
    app.stop().await;
}
