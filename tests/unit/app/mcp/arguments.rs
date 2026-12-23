use super::*;
use std::collections::BTreeMap;

const UNKNOWN_WORD: &str = "finished_ish";
const COUNTED_FROM_ZERO: [&str; 2] = ["offset", "window"];
const NO_MOST: [&str; 3] = ["offset", "version", "window"];
const MOST_LISTED_BYTES: usize = 32_000;
const WORDS: [(&str, &str); 22] = [
    ("list_underlyings", "kind"),
    ("list_underlyings", "source"),
    ("find_instruments", "kind"),
    ("get_bars", "timeframe"),
    ("list_runs", "status"),
    ("list_jobs", "status"),
    ("list_jobs", "order"),
    ("get_run_daily", "weekday"),
    ("get_run_trades", "weekday"),
    ("get_run_trades", "side"),
    ("get_run_trades", "exit_reason"),
    ("get_run_trades", "result"),
    ("get_run_trades", "sort"),
    ("get_run_trades", "order"),
    ("get_run_breakdown", "by"),
    ("get_run_breakdown", "weekday"),
    ("get_run_breakdown", "side"),
    ("get_run_breakdown", "exit_reason"),
    ("get_run_breakdown", "result"),
    ("get_sweep_trials", "sort"),
    ("get_sweep_trials", "order"),
    ("get_sweep_surface", "metric"),
];

fn arguments_of(tool: &Tool) -> BTreeMap<String, Value> {
    let schema = listed(tool).input_schema;
    let properties = schema.get("properties").and_then(Value::as_object).cloned();
    properties.unwrap_or_default().into_iter().collect()
}

fn asked(tool: &Tool, name: &str, value: Value) -> Result<Ask, ToolError> {
    let mut given: Value = serde_json::from_str(tool.example).unwrap();
    given[name] = value;
    (tool.ask)(given)
}

fn refusal(tool: &Tool, name: &str, value: Value) -> String {
    match asked(tool, name, value.clone()) {
        Err(ToolError::BadArguments(message)) => message,
        other => panic!("{}: {name} took {value}: {other:?}", tool.name),
    }
}

fn holds(property: &Value, kind: &str) -> bool {
    match &property["type"] {
        Value::String(one) => one == kind,
        Value::Array(kinds) => kinds.iter().any(|each| each == kind),
        _ => false,
    }
}

#[test]
fn every_argument_of_every_tool_says_what_it_takes_and_its_most() {
    for tool in all() {
        for (name, property) in arguments_of(tool) {
            let place = format!("{}: {name}", tool.name);
            let words = property["description"].as_str().unwrap_or_default();
            assert!(words.len() >= 10, "{place} has no description");
            if !holds(&property, "integer") {
                continue;
            }
            let least = property["minimum"].as_u64();
            let from = u64::from(!COUNTED_FROM_ZERO.contains(&name.as_str()));
            assert_eq!(least, Some(from), "{place}");
            match property["maximum"].as_u64() {
                Some(most) => assert!(words.contains(&most.to_string()), "{place}: {words}"),
                None => assert!(NO_MOST.contains(&name.as_str()), "{place} names no maximum"),
            }
        }
    }
}

#[test]
fn a_number_outside_an_argument_s_bounds_is_refused_naming_its_most() {
    let mut met = 0;
    for tool in all() {
        for (name, property) in arguments_of(tool) {
            let Some(most) = property["maximum"].as_u64() else {
                continue;
            };
            met += 1;
            let refused = refusal(tool, &name, json!(most + 1));
            assert!(
                refused.contains(&most.to_string()),
                "{}: {refused}",
                tool.name
            );
            refusal(tool, &name, json!(0));
            let taken = asked(tool, &name, json!(most));
            assert!(taken.is_ok(), "{}: {name} at {most}: {taken:?}", tool.name);
        }
    }
    assert!(met >= 10, "only {met} arguments name a maximum");
}

#[test]
fn a_word_a_filter_does_not_know_is_refused_naming_the_words_it_does() {
    for (tool, name) in WORDS {
        let tool = find(tool).unwrap();
        let properties = arguments_of(tool);
        let property = &properties[name];
        let refused = refusal(tool, name, json!(UNKNOWN_WORD));
        assert!(refused.contains(name), "{}: {refused}", tool.name);
        let words: Vec<String> = match property["enum"].as_array() {
            Some(words) => words
                .iter()
                .map(|word| word.as_str().unwrap().to_string())
                .collect(),
            None => {
                let listed = property["description"].as_str().unwrap();
                let known = refused.split(&[' ', ','][..]);
                let known = known.filter(|word| !word.is_empty() && listed.contains(word));
                known.map(str::to_string).collect()
            }
        };
        assert!(words.len() >= 2, "{}: {name} names no words", tool.name);
        for word in words {
            assert!(refused.contains(&word), "{}: {name}: {refused}", tool.name);
        }
    }
}

#[test]
fn every_argument_with_a_fixed_set_of_words_is_one_this_file_checks() {
    for tool in all() {
        for (name, property) in arguments_of(tool) {
            if property.get("enum").is_some() && name != "manual" {
                let held = WORDS.contains(&(tool.name, name.as_str()));
                assert!(held, "{}: {name}", tool.name);
            }
        }
    }
}

#[test]
fn several_words_are_taken_where_the_route_takes_several() {
    let taken = asked(
        &crate::mcp::research::LIST_JOBS,
        "status",
        json!("queued,running"),
    );
    assert!(taken.is_ok(), "{taken:?}");
    let refused = refusal(
        &crate::mcp::research::LIST_JOBS,
        "status",
        json!("queued,finished"),
    );
    assert!(refused.contains("claimed"), "{refused}");
}

#[test]
fn the_list_of_tools_stays_small() {
    let tools: Vec<rmcp::model::Tool> = all().into_iter().map(listed).collect();
    let bytes = serde_json::to_string(&tools).unwrap().len();
    assert!(bytes <= MOST_LISTED_BYTES, "tools/list is {bytes} bytes");
}

#[test]
fn a_view_is_base_or_an_adjustment_s_id_in_every_tool_that_takes_one() {
    let mut met = 0;
    for tool in all() {
        if !arguments_of(tool).contains_key("view") {
            continue;
        }
        met += 1;
        assert!(asked(tool, "view", json!("base")).is_ok(), "{}", tool.name);
        let refused = refusal(tool, "view", json!("current"));
        assert!(refused.contains("base"), "{}: {refused}", tool.name);
    }
    assert_eq!(met, 5);
}
