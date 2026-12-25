use crate::cli::{UsageError, once, value_of};
use ssp_core::whatif::days::Index;
use ssp_core::whatif::lock::Question;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WhatIfArgs {
    Measure(MeasureArgs),
    Exam(ExamArgs),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    pub candles: PathBuf,
    pub admin: PathBuf,
    pub out: PathBuf,
    pub commit: String,
    pub threads: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureArgs {
    pub folders: Folders,
    pub underlying: Index,
    pub choose: bool,
    pub without_settled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExamArgs {
    pub folders: Folders,
    pub question: Question,
    pub rule: PathBuf,
    pub open: bool,
}

const VALUES: [&str; 8] = [
    "--candles",
    "--admin",
    "--out",
    "--commit",
    "--threads",
    "--underlying",
    "--question",
    "--rule",
];
const ASKED: [Question; 2] = [Question::Rule2024, Question::RuleSensex];
const SWITCHES: [&str; 3] = ["--choose", "--without-settled", "--open"];
const MEASURE: [&str; 3] = ["--underlying", "--choose", "--without-settled"];
const EXAM: [&str; 3] = ["--question", "--rule", "--open"];
const COMMIT_DIGITS: std::ops::RangeInclusive<usize> = 7..=40;

#[derive(Default)]
struct Given {
    values: [Option<String>; VALUES.len()],
    switches: [Option<()>; SWITCHES.len()],
}

impl Given {
    fn read(
        mut args: impl Iterator<Item = String>,
        foreign: &[&'static str],
    ) -> Result<Self, UsageError> {
        let mut given = Self::default();
        while let Some(flag) = args.next() {
            let at = |names: &[&'static str]| names.iter().position(|name| *name == flag);
            if at(foreign).is_some() {
                return Err(UsageError::UnknownFlag(flag));
            }
            match (at(&VALUES), at(&SWITCHES)) {
                (Some(at), _) => {
                    let value = value_of(&mut args, VALUES[at])?;
                    once(&mut given.values[at], value, VALUES[at])?;
                }
                (_, Some(at)) => once(&mut given.switches[at], (), SWITCHES[at])?,
                _ => return Err(UsageError::UnknownFlag(flag)),
            }
        }
        Ok(given)
    }

    fn optional(&mut self, flag: &'static str) -> Option<String> {
        let at = VALUES.iter().position(|name| *name == flag)?;
        self.values[at].take()
    }

    fn needed(&mut self, flag: &'static str) -> Result<String, UsageError> {
        self.optional(flag)
            .ok_or(UsageError::MissingWhatIfFlag(flag))
    }

    fn is_set(&self, flag: &'static str) -> bool {
        let mut switches = SWITCHES.iter().zip(&self.switches);
        switches.any(|(name, given)| *name == flag && given.is_some())
    }

    fn folders(&mut self) -> Result<Folders, UsageError> {
        let bad = |flag: &'static str, value: String| UsageError::BadWhatIfValue { flag, value };
        let threads = match self.optional("--threads") {
            None => 1,
            Some(value) => value
                .parse()
                .ok()
                .filter(|threads| *threads > 0)
                .ok_or_else(|| bad("--threads", value))?,
        };
        let (candles, admin) = (self.needed("--candles")?, self.needed("--admin")?);
        let (out, commit) = (self.needed("--out")?, self.needed("--commit")?);
        let is_hash = COMMIT_DIGITS.contains(&commit.len())
            && commit
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        match is_hash {
            false => Err(bad("--commit", commit)),
            true => Ok(Folders {
                candles: PathBuf::from(candles),
                admin: PathBuf::from(admin),
                out: PathBuf::from(out),
                commit,
                threads,
            }),
        }
    }
}

pub(crate) fn parse_whatif(
    mut args: impl Iterator<Item = String>,
) -> Result<WhatIfArgs, UsageError> {
    match args.next().as_deref() {
        None => Err(UsageError::MissingWhatIf),
        Some("measure") => {
            let mut given = Given::read(args, &EXAM)?;
            let folders = given.folders()?;
            let name = given.needed("--underlying")?;
            let underlying = Index::from_name(&name).filter(|index| *index == Index::Nifty);
            Ok(WhatIfArgs::Measure(MeasureArgs {
                folders,
                underlying: underlying.ok_or(UsageError::NotMeasured(name))?,
                choose: given.is_set("--choose"),
                without_settled: given.is_set("--without-settled"),
            }))
        }
        Some("exam") => {
            let mut given = Given::read(args, &MEASURE)?;
            let folders = given.folders()?;
            let name = given.needed("--question")?;
            let question = Question::from_name(&name).filter(|question| ASKED.contains(question));
            Ok(WhatIfArgs::Exam(ExamArgs {
                folders,
                question: question.ok_or(UsageError::NotAQuestion(name))?,
                rule: PathBuf::from(given.needed("--rule")?),
                open: given.is_set("--open"),
            }))
        }
        Some(other) => Err(UsageError::UnknownWhatIf(other.to_string())),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/cli_whatif.rs"]
mod tests;
