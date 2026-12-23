use super::*;
use std::collections::HashSet;

const ROUTES: &str = include_str!("../../../../crates/ssp-app/src/http/routes.rs");
const WRITE_NOTHING: [&str; 2] = ["/api/v1/strategies/validate", "/api/v1/runs/compare"];

fn fits_the_name_characters(name: &str) -> bool {
    (1..=128).contains(&name.len())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn matches_template(path: &str, template: &str) -> bool {
    let path: Vec<&str> = path.split('/').collect();
    let template: Vec<&str> = template.split('/').collect();
    path.len() == template.len()
        && path
            .iter()
            .zip(&template)
            .all(|(part, pattern)| pattern.starts_with('{') || part == pattern)
}

#[test]
fn names_are_unique_and_fit_the_specifications_characters() {
    let mut seen = HashSet::new();
    for tool in all() {
        assert!(fits_the_name_characters(tool.name), "{}", tool.name);
        assert!(seen.insert(tool.name), "{} twice", tool.name);
        assert!(!tool.title.is_empty() && !tool.description.is_empty());
        assert!(!tool.less.is_empty(), "{}", tool.name);
    }
}

#[test]
fn every_rows_route_is_served_and_its_example_asks_for_it() {
    for tool in all() {
        let example: Value = serde_json::from_str(tool.example).unwrap();
        let asked = (tool.ask)(example).unwrap_or_else(|error| panic!("{}: {error:?}", tool.name));
        match (tool.route, asked) {
            (
                Some((method, template)),
                Ask::Route {
                    method: sent, path, ..
                },
            ) => {
                assert!(
                    ROUTES.contains(&format!("\"{template}\"")),
                    "{}: {template} is not in routes()",
                    tool.name
                );
                assert_eq!(sent.as_str(), method, "{}", tool.name);
                assert!(matches_template(&path, template), "{}: {path}", tool.name);
            }
            (None, Ask::Text(_)) => {}
            _ => panic!("{}: its route and its ask disagree", tool.name),
        }
    }
}

#[test]
fn every_rows_method_is_get_but_for_the_two_posts_that_write_nothing() {
    for tool in all() {
        if let Some((method, template)) = tool.route {
            if method == "POST" {
                assert!(WRITE_NOTHING.contains(&template), "{}", tool.name);
            } else {
                assert_eq!(method, "GET", "{}", tool.name);
            }
        }
    }
}

#[test]
fn a_wrong_argument_is_refused_by_name() {
    let refused = (MARKET_STATUS.ask)(serde_json::json!({"days": 3}));
    match refused {
        Err(ToolError::BadArguments(message)) => assert!(message.contains("days"), "{message}"),
        _ => panic!("an unknown argument was taken"),
    }
}

#[test]
fn a_listed_tool_only_reads_and_says_so() {
    let listed = listed(&MARKET_STATUS);
    let annotations = listed.annotations.unwrap();
    assert_eq!(annotations.read_only_hint, Some(true));
    assert_eq!(annotations.open_world_hint, Some(false));
    assert_eq!(
        listed.input_schema.get("type"),
        Some(&serde_json::json!("object"))
    );
}

#[test]
fn a_too_large_hint_names_an_argument_or_another_tool_or_says_there_is_none() {
    for tool in all() {
        let schema = serde_json::to_value((tool.input)()).unwrap();
        let names: Vec<String> = schema["properties"]
            .as_object()
            .map(|properties| properties.keys().cloned().collect())
            .unwrap_or_default();
        let named = names.iter().any(|name| {
            tool.less
                .split(|each: char| !each.is_ascii_alphanumeric() && each != '_')
                .any(|word| word == name)
        });
        let elsewhere = all()
            .iter()
            .any(|other| other.name != tool.name && tool.less.contains(other.name));
        assert!(
            named || elsewhere || tool.less.ends_with("takes nothing to shorten it"),
            "{}: {}",
            tool.name,
            tool.less
        );
    }
}

#[test]
fn the_lists_said_to_be_newest_first_ask_their_routes_for_that_order() {
    for name in [
        "list_runs",
        "list_shared_runs",
        "list_sweeps",
        "list_strategies",
    ] {
        let tool = find(name).unwrap();
        assert!(tool.description.contains("newest first"), "{name}");
        let Ask::Route { query, .. } = (tool.ask)(json!({})).unwrap() else {
            panic!("{name} asks no route");
        };
        let newest = ("order", "newest".to_string());
        assert!(query.contains(&newest), "{name}: {query:?}");
    }
}

#[test]
fn the_lists_of_named_things_search_by_name() {
    for name in ["list_runs", "list_strategies"] {
        let tool = find(name).unwrap();
        let Ok(Ask::Route { query, .. }) = (tool.ask)(json!({"q": "strangle"})) else {
            panic!("{name} takes no q");
        };
        assert!(query.contains(&("q", "strangle".to_string())), "{name}");
    }
}

#[test]
fn the_descriptions_say_what_an_answer_holds_and_where_the_rest_is() {
    for (name, words) in [
        ("get_strategy", "without their documents"),
        ("get_run", "get_run_metrics"),
        ("get_run_metrics", "why each unknown figure is unknown"),
        ("get_run_breakdown", "counts legs"),
        ("compare_runs", "whole range"),
        ("compare_runs", "base"),
        ("list_underlyings", "limit"),
        ("validate_strategy", "check again"),
        ("list_runs", "headline"),
    ] {
        let description = find(name).unwrap().description;
        assert!(description.contains(words), "{name}: {description}");
    }
    assert!(
        !find("get_strategy")
            .unwrap()
            .description
            .contains("latest version's document")
    );
}
