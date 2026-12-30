use crate::whatif::behind;
use crate::whatif::days::{Index, Lock};
use crate::whatif::form::Form;
use crate::whatif::lock::Question;
use crate::whatif::rule::ChosenRule;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use time::Date;

pub const ANSWERED_FILE: &str = "answered.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Method {
    pub form: Form,
    pub version: u32,
    pub bends: bool,
    pub run_minutes: usize,
    pub remembers: bool,
    pub one_size: bool,
    #[serde(default)]
    pub every_day: bool,
    #[serde(default)]
    pub like: bool,
    #[serde(default)]
    pub whole: bool,
    #[serde(default)]
    pub like_smile: bool,
    #[serde(default)]
    pub own_clock: bool,
    #[serde(default)]
    pub like_morning: bool,
}

impl Method {
    pub fn of(rule: &ChosenRule, paths: behind::Form) -> Self {
        Self {
            form: rule.form,
            version: rule.version,
            bends: rule.bends_sha256.is_some(),
            run_minutes: paths.run,
            remembers: paths.remembers,
            one_size: paths.one_size,
            every_day: paths.every_day,
            like: paths.like,
            whole: paths.whole,
            like_smile: paths.like_smile,
            own_clock: paths.own_clock,
            like_morning: paths.like_morning,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub question: Question,
    pub method: Method,
    pub rule_sha256: String,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answered {
    passed: Vec<Question>,
}

fn asks_the_paths(question: Question) -> bool {
    matches!(question, Question::Paths2024 | Question::PathsSinceSep2026)
}

impl Answered {
    pub fn of(answers: &[Answer], method: Method) -> Self {
        let counts = |answer: &&Answer| answer.method == method && asks_the_paths(answer.question);
        let of = |question: Question| {
            let mut asked = answers.iter().filter(counts);
            let mut asked = asked.by_ref().filter(|answer| answer.question == question);
            let first = asked.next();
            first.is_some_and(|first| first.passed && asked.all(|answer| answer.passed))
        };
        let passed = Question::ALL.into_iter().filter(|question| of(*question));
        Self {
            passed: passed.collect(),
        }
    }

    pub fn read(folder: &Path, method: Method, rule_sha256: &str) -> Result<Self, String> {
        let path = folder.join(ANSWERED_FILE);
        let named = |error: String| format!("{}: {error}", path.display());
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(named(error.to_string())),
        };
        let answers: Vec<Answer> =
            serde_json::from_slice(&bytes).map_err(|error| named(error.to_string()))?;
        for answer in &answers {
            let question = answer.question.name();
            if answer.method != method {
                tracing::warn!("what if: {question} was asked of another method and opens nothing");
            } else if answer.rule_sha256 != rule_sha256 {
                tracing::info!("what if: {question} was asked with another file of the rule");
            }
        }
        Ok(Self::of(&answers, method))
    }

    pub fn may_start(&self, index: Index, date: Date) -> bool {
        let opened = |question: &Question| question.index() == index && question.covers(date);
        Lock::on(index, date).is_none() || self.passed.iter().any(opened)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/answered.rs"]
pub(crate) mod tests;
