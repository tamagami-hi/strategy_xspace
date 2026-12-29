use crate::mcp::tools::{Ask, Tool, ToolError, arguments, plain, schema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

pub const MANUALS: [(&str, &str); 9] = [
    (
        "getting-started",
        include_str!("../../../../docs/manual/getting-started.md"),
    ),
    (
        "strategies",
        include_str!("../../../../docs/manual/strategies.md"),
    ),
    (
        "expressions",
        include_str!("../../../../docs/manual/expressions.md"),
    ),
    ("sweeps", include_str!("../../../../docs/manual/sweeps.md")),
    (
        "simulator",
        include_str!("../../../../docs/manual/simulator.md"),
    ),
    (
        "what-if",
        include_str!("../../../../docs/manual/what-if.md"),
    ),
    (
        "underlyings",
        include_str!("../../../../docs/manual/underlyings.md"),
    ),
    (
        "feed-api",
        include_str!("../../../../docs/manual/feed-api.md"),
    ),
    ("claude", include_str!("../../../../docs/manual/claude.md")),
];

pub struct Section<'a> {
    pub heading: &'a str,
    pub parts: Vec<&'a str>,
    pub text: &'a str,
}

const FENCE: &str = "```";
const SECTION: &str = "## ";
const PART: &str = "### ";

fn headed_lines<'a>(text: &'a str, mark: &str) -> Vec<(usize, &'a str)> {
    let mut found = Vec::new();
    let mut fenced = false;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with(FENCE) {
            fenced = !fenced;
        } else if !fenced && let Some(heading) = line.strip_prefix(mark) {
            found.push((at, heading.trim()));
        }
        at += line.len();
    }
    found
}

pub fn sections(text: &str) -> (&str, Vec<Section<'_>>) {
    let starts = headed_lines(text, SECTION);
    let lead = &text[..starts.first().map_or(text.len(), |(at, _)| *at)];
    let found = starts
        .iter()
        .enumerate()
        .map(|(index, &(start, heading))| {
            let end = starts.get(index + 1).map_or(text.len(), |(at, _)| *at);
            let body = &text[start..end];
            let parts = headed_lines(body, PART).into_iter();
            Section {
                heading,
                parts: parts.map(|(_, part)| part).collect(),
                text: body,
            }
        })
        .collect();
    (lead, found)
}

fn asked_for<'a, 'b>(found: &'b [Section<'a>], asked: &str) -> Option<&'b Section<'a>> {
    let named = found.iter().find(|section| section.heading == asked);
    named.or_else(|| found.iter().find(|section| section.parts.contains(&asked)))
}

fn manual_names() -> Vec<&'static str> {
    MANUALS.iter().map(|(name, _)| *name).collect()
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ManualArguments {
    #[schemars(description = "The manual's name.", extend("enum" = manual_names()))]
    pub manual: String,
    #[schemars(
        description = "One of the manual's headings as the call without section lists them; a \
                       heading in parts gives the section that holds it."
    )]
    pub section: Option<String>,
}

pub fn manual_ask(value: Value) -> Result<Ask, ToolError> {
    let given: ManualArguments = arguments(value)?;
    let Some((name, text)) = MANUALS.iter().find(|(name, _)| *name == given.manual) else {
        return Err(ToolError::BadArguments(format!(
            "manual is one of {}",
            manual_names().join(", ")
        )));
    };
    let (lead, found) = sections(text);
    let answer = match given.section {
        None => json!({
            "manual": name,
            "sections": found
                .iter()
                .map(|section| {
                    json!({
                        "heading": section.heading,
                        "parts": section.parts,
                        "bytes": section.text.len(),
                    })
                })
                .collect::<Vec<_>>(),
            "text": lead,
        }),
        Some(asked) => {
            let Some(section) = asked_for(&found, &asked) else {
                let headings: Vec<&str> = found.iter().map(|section| section.heading).collect();
                return Err(ToolError::BadArguments(format!(
                    "section is one of the manual's headings: {}",
                    headings.join("; ")
                )));
            };
            json!({"manual": name, "section": section.heading, "text": section.text})
        }
    };
    Ok(Ask::Text(answer.to_string()))
}

pub const READ_MANUAL: Tool = Tool {
    name: "read_manual",
    title: "Read a manual",
    description: "StrategySpace's manuals: getting-started, strategies, expressions, sweeps, \
                  simulator, underlyings, feed-api and claude (what this connection can do). \
                  Without section it lists the manual's \
                  sections with the headings in each and their sizes, and gives its opening; \
                  with one it gives that section. Read strategies and expressions before writing or judging a strategy.",
    less: "pass one section of the manual",
    route: None,
    example: r#"{"manual":"strategies"}"#,
    input: schema::<ManualArguments>,
    ask: manual_ask,
    cut: plain,
};

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/manuals.rs"]
mod tests;
