use super::document::Document;
use super::issue::{Code, Issue, Pointer};
use super::json::parse;
use super::params::check_params;
use super::read::Reader;
use super::read_document::document;
use super::validate::Validation;

pub(super) fn read_text(text: &str) -> Result<(Option<Document>, Vec<Issue>), Issue> {
    let json = parse(text).map_err(|error| {
        let message = format!(
            "not JSON: expected {} at byte {}",
            error.expected, error.offset
        );
        Issue::new(Code::Type, &Pointer::root(), message)
    })?;
    let mut reader = Reader::default();
    let read = document(&mut reader, &json);
    if let Some(read) = &read {
        check_params(&mut reader, &read.parameters);
    }
    Ok((read, reader.issues))
}

pub fn read_alone(text: &str) -> Validation {
    match read_text(text) {
        Ok((read, issues)) => {
            let errors = issues.iter().any(|issue| !issue.is_warning());
            Validation {
                document: read.filter(|_| !errors),
                issues,
            }
        }
        Err(issue) => Validation {
            document: None,
            issues: vec![issue],
        },
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_alone.rs"]
mod tests;
