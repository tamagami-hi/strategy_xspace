use crate::isolation::{insert_run, insert_strategy, world};
use crate::mcp::{Client, answer, connect_as, refusal};
use crate::results::done_run;
use serde_json::{Value, json};
use uuid::Uuid;

const FILTERED: [(&str, &str); 9] = [
    ("get_run_trades", "side"),
    ("get_run_trades", "exit_reason"),
    ("get_run_trades", "result"),
    ("get_run_trades", "sort"),
    ("get_run_trades", "order"),
    ("get_run_breakdown", "by"),
    ("get_run_breakdown", "side"),
    ("get_run_breakdown", "exit_reason"),
    ("get_run_breakdown", "result"),
];

async fn walked(client: &Client, name: &'static str) -> Vec<Value> {
    let mut found = Vec::new();
    let mut asked = json!({"limit": 2});
    loop {
        let page = answer(client, name, asked.clone()).await;
        found.extend(page["items"].as_array().unwrap().iter().cloned());
        match page["next_cursor"].as_str() {
            Some(cursor) => asked["cursor"] = json!(cursor),
            None => return found,
        }
    }
}

#[tokio::test]
async fn claude_s_lists_come_newest_first_with_a_time_on_every_row() {
    let world = world().await;
    let (app, alice) = (&world.app, world.alice.1.id);
    let (mut runs, mut strategies) = (vec![world.run], vec![world.strategy]);
    for name in ["Second", "Third", "Fourth"] {
        runs.push(insert_run(app, alice, world.strategy, name).await);
        strategies.push(insert_strategy(app, alice, name).await);
    }
    let client = connect_as(app, "alice", "alice.access").await;
    let newest_first = |made: &[Uuid]| -> Vec<Value> {
        let newest = made.iter().rev();
        newest.map(|id| json!(id.to_string())).collect()
    };
    for (name, made) in [("list_runs", &runs), ("list_strategies", &strategies)] {
        let rows = walked(&client, name).await;
        let ids: Vec<Value> = rows.iter().map(|row| row["id"].clone()).collect();
        assert_eq!(ids, newest_first(made), "{name}");
        for row in rows {
            assert!(row["created_ts"].is_i64(), "{name}: {row}");
        }
    }
    let found = answer(&client, "list_strategies", json!({"q": "third"})).await;
    assert_eq!(found["total"], 1, "{found}");
    world.app.stop().await;
}

#[tokio::test]
async fn a_status_no_run_or_job_has_is_refused_naming_the_ones_they_have() {
    let world = world().await;
    let client = connect_as(&world.app, "alice", "alice.access").await;
    for name in ["list_runs", "list_jobs"] {
        let refused = refusal(&client, name, json!({"status": "finished"})).await;
        assert_eq!(refused["error"]["code"], "bad_arguments", "{refused}");
        let message = refused["error"]["message"].as_str().unwrap();
        assert!(message.contains("done"), "{name}: {message}");
        let done = answer(&client, name, json!({"status": "done"})).await;
        assert!(done["items"].is_array(), "{name}: {done}");
    }
    world.app.stop().await;
}

#[tokio::test]
async fn every_word_a_run_tool_s_schema_lists_is_one_its_route_takes() {
    let done = done_run().await;
    let client = connect_as(&done.app, "ann", "ann.access").await;
    let tools = client.list_tools(None).await.unwrap().tools;
    for (name, argument) in FILTERED {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap();
        let schema = Value::Object((*tool.input_schema).clone());
        let words = schema["properties"][argument]["enum"].as_array().cloned();
        for word in words.unwrap_or_else(|| panic!("{name}: {argument} lists no words")) {
            let mut given = json!({"run_id": done.run, "by": "leg"});
            if name == "get_run_trades" {
                given = json!({"run_id": done.run});
            }
            given[argument] = word;
            answer(&client, name, given).await;
        }
        done.app.clock.advance(time::Duration::seconds(1));
    }
    done.app.stop().await;
}

#[tokio::test]
async fn a_comparison_takes_base_as_a_view_and_says_which_view_each_run_was_read_in() {
    let done = done_run().await;
    let client = connect_as(&done.app, "ann", "ann.access").await;
    let run = done.run.to_string();
    let asked = json!({"run_ids": [run], "views": {run.clone(): "base"}});
    let compared = answer(&client, "compare_runs", asked).await;
    assert_eq!(compared["runs"][0]["view"], "base", "{compared}");
    done.app.stop().await;
}
