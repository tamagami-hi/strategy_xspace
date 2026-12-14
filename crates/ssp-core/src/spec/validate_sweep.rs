use super::document::Document;
use super::issue::{Code, Issue, Pointer};
use super::read_params::defaults;
use super::resolve::resolve;
use super::validate::field_rules;
use super::values::ParamValue;
use crate::sweep::declared::declared;

const MOST_SWEPT: usize = 10_000;

fn shown(value: &ParamValue) -> String {
    match value {
        ParamValue::Number(text) => text.clone(),
        ParamValue::Text(text) => format!("\"{text}\""),
    }
}

fn refusal(document: &Document, name: &str, value: &ParamValue, base: &[Issue]) -> Option<String> {
    let mut values = defaults(&document.parameters);
    values.insert(name.to_string(), value.clone());
    let Some(resolved) = resolve(document, &values) else {
        return Some("does not fit the field that reads it".to_string());
    };
    let known = |issue: &Issue| {
        let seen = base.iter();
        seen.into_iter()
            .any(|seen| seen.code == issue.code && seen.path == issue.path)
    };
    field_rules(&resolved)
        .into_iter()
        .find(|issue| !issue.is_warning() && !known(issue))
        .map(|issue| format!("gives {}: {}", issue.path, issue.message))
}

pub(super) fn swept_limits(document: &Document, base: &[Issue]) -> Vec<Issue> {
    let Ok(swept) = declared(&document.parameters, MOST_SWEPT) else {
        return Vec::new();
    };
    let root = Pointer::root().key("parameters");
    swept
        .iter()
        .filter_map(|parameter| {
            let refused: Vec<(&ParamValue, String)> = parameter
                .values
                .iter()
                .filter_map(|value| {
                    let why = refusal(document, &parameter.name, value, base)?;
                    Some((value, why))
                })
                .collect();
            let (value, why) = refused.first()?;
            let mut message = format!("the value {} {why}", shown(value));
            if refused.len() > 1 {
                let count = format!(
                    " ({} of the sweep's {} values are refused)",
                    refused.len(),
                    parameter.values.len()
                );
                message.push_str(&count);
            }
            Some(Issue::new(
                Code::ParamType,
                &root.key(&parameter.name).key("sweep"),
                message,
            ))
        })
        .collect()
}
