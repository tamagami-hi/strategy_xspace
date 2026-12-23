use crate::mcp::tools::{Ask, Tool, ToolError, arguments, plain, schema};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

pub const MANUALS: [(&str, &str); 8] = [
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
    pub text: &'a str,
}

pub fn sections(text: &str) -> (&str, Vec<Section<'_>>) {
    let mut starts = Vec::new();
    let mut fenced = false;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced && line.starts_with("## ") {
            starts.push(at);
        }
        at += line.len();
    }
    let lead = &text[..starts.first().copied().unwrap_or(text.len())];
    let found = starts
        .iter()
        .enumerate()
        .map(|(index, &start)| {
            let end = starts.get(index + 1).copied().unwrap_or(text.len());
            let body = &text[start..end];
            let heading = body.lines().next().unwrap_or("")[3..].trim();
            Section {
                heading,
                text: body,
            }
        })
        .collect();
    (lead, found)
}

fn names() -> String {
    MANUALS
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ManualArguments {
    pub manual: String,
    pub section: Option<String>,
}

pub fn manual_ask(value: Value) -> Result<Ask, ToolError> {
    let given: ManualArguments = arguments(value)?;
    let Some((name, text)) = MANUALS.iter().find(|(name, _)| *name == given.manual) else {
        return Err(ToolError::BadArguments(format!(
            "manual is one of {}",
            names()
        )));
    };
    let (lead, found) = sections(text);
    let answer = match given.section {
        None => json!({
            "manual": name,
            "sections": found
                .iter()
                .map(|section| json!({"heading": section.heading, "bytes": section.text.len()}))
                .collect::<Vec<_>>(),
            "text": lead,
        }),
        Some(asked) => {
            let Some(section) = found.iter().find(|section| section.heading == asked) else {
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
                  sections with their sizes and gives its opening; with one it gives that \
                  section. Read strategies and expressions before writing or judging a strategy.",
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
