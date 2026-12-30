use crate::cli::{UsageError, once, value_of};
use crate::cli_whatif_drawn::{
    ANSWERED, DAYS, EVENTS, MEMBERS, MINUTES, PARTS, PATHS, REDRAW, SHARES, SharesArgs, VARIANT,
    WEIGHTS,
};
pub use crate::cli_whatif_drawn::{PathsArgs, PathsExam, RedrawArgs};
use ssp_core::whatif::days::Index;
use ssp_core::whatif::lock::Question;
use std::path::PathBuf;
use std::str::FromStr;

mod early;
mod laid;
mod levels;
pub use early::EarlyArgs;
pub use laid::LaidArgs;
pub use levels::LevelsArgs;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WhatIfArgs {
    Measure(MeasureArgs),
    Time(TimeArgs),
    Bend(BendArgs),
    Spreads(SpreadsArgs),
    Exam(ExamArgs),
    Peak(PeakArgs),
    Later(LaterArgs),
    Early(EarlyArgs),
    Past(Folders),
    Shares(SharesArgs),
    Redraw(RedrawArgs),
    Paths(PathsArgs),
    Laid(LaidArgs),
    Levels(LevelsArgs),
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
    pub clock_all_alike: bool,
    pub dials_remember: bool,
    pub bent: Option<BentArgs>,
    pub finer: bool,
    pub follow: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BentArgs {
    pub bends: PathBuf,
    pub rule: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeArgs {
    pub folders: Folders,
    pub underlying: Index,
    pub bends: Option<PathBuf>,
    pub finer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BendArgs {
    pub folders: Folders,
    pub underlying: Index,
    pub finer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeakArgs {
    pub folders: Folders,
    pub rule: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaterArgs {
    pub folders: Folders,
    pub rule: PathBuf,
    pub finer: bool,
    pub ceiling: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExamArgs {
    pub folders: Folders,
    pub question: Question,
    pub rule: PathBuf,
    pub archive: Option<PathBuf>,
    pub openings: Option<PathBuf>,
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpreadsArgs {
    pub folders: Folders,
    pub archive: PathBuf,
    pub underlying: Index,
}

const VALUES: [&str; 26] = [
    levels::CASES,
    ANSWERED,
    "--candles",
    "--admin",
    "--out",
    "--commit",
    "--threads",
    "--underlying",
    "--question",
    "--rule",
    "--bends",
    "--archive",
    "--openings",
    "--past",
    "--day",
    MINUTES,
    "--recent",
    "--paths",
    "--seed",
    DAYS,
    PARTS,
    VARIANT,
    EVENTS,
    SHARES,
    WEIGHTS,
    MEMBERS,
];
const ASKED: [Question; 3] = [
    Question::Rule2024,
    Question::RuleSensex,
    Question::RuleQuotes,
];
const CLOCK_ALL_ALIKE: &str = "--clock-all-alike";
const DIALS_REMEMBER: &str = "--dials-remember";
const FINER: &str = "--finer";
const FOLLOW: &str = "--follow";
const SWITCHES: [&str; 7] = [
    "--choose",
    "--open",
    CLOCK_ALL_ALIKE,
    DIALS_REMEMBER,
    FINER,
    FOLLOW,
    CEILING,
];
const EVERY: [&str; 5] = ["--candles", "--admin", "--out", "--commit", "--threads"];
const MEASURE: [&str; 8] = [
    FINER,
    FOLLOW,
    "--underlying",
    "--choose",
    CLOCK_ALL_ALIKE,
    DIALS_REMEMBER,
    "--bends",
    "--rule",
];
const TIME: [&str; 3] = ["--underlying", "--bends", FINER];
const BEND: [&str; 2] = ["--underlying", FINER];
const PEAK: [&str; 1] = ["--rule"];
const CEILING: &str = "--ceiling";
const LATER: [&str; 3] = ["--rule", FINER, CEILING];
const EXAM: [&str; 5] = ["--question", "--rule", "--archive", "--openings", "--open"];
const SPREADS: [&str; 2] = ["--underlying", "--archive"];
const TIMED: [Index; 2] = [Index::Nifty, Index::Banknifty];
const COMMIT_DIGITS: std::ops::RangeInclusive<usize> = 7..=40;

pub(crate) fn bad(flag: &'static str, value: String) -> UsageError {
    UsageError::BadWhatIfValue { flag, value }
}

#[derive(Default)]
pub(crate) struct Given {
    values: [Option<String>; VALUES.len()],
    switches: [Option<()>; SWITCHES.len()],
}

impl Given {
    fn read(
        mut args: impl Iterator<Item = String>,
        its_own: &[&'static str],
    ) -> Result<Self, UsageError> {
        let mut given = Self::default();
        while let Some(flag) = args.next() {
            let at = |names: &[&'static str]| names.iter().position(|name| *name == flag);
            if at(&EVERY).or(at(its_own)).is_none() {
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

    pub(crate) fn optional(&mut self, flag: &'static str) -> Option<String> {
        let at = VALUES.iter().position(|name| *name == flag)?;
        self.values[at].take()
    }

    pub(crate) fn needed(&mut self, flag: &'static str) -> Result<String, UsageError> {
        self.optional(flag)
            .ok_or(UsageError::MissingWhatIfFlag(flag))
    }

    fn index(&mut self, of: &[Index]) -> Result<Index, UsageError> {
        let name = self.needed("--underlying")?;
        let asked = Index::from_name(&name).filter(|index| of.contains(index));
        asked.ok_or(UsageError::NotMeasured(name))
    }

    pub(crate) fn is_set(&self, flag: &'static str) -> bool {
        let mut switches = SWITCHES.iter().zip(&self.switches);
        switches.any(|(name, given)| *name == flag && given.is_some())
    }

    pub(crate) fn number<T: FromStr>(
        &mut self,
        flag: &'static str,
        usual: T,
    ) -> Result<T, UsageError> {
        match self.optional(flag) {
            None => Ok(usual),
            Some(value) => value.parse().map_err(|_| bad(flag, value)),
        }
    }

    pub(crate) fn folders(&mut self) -> Result<Folders, UsageError> {
        let threads = match self.optional("--threads") {
            None => 1,
            Some(value) => value
                .parse()
                .ok()
                .filter(|threads| *threads > 0)
                .ok_or_else(|| bad("--threads", value))?,
        };
        let processors = std::thread::available_parallelism().map_or(1, usize::from);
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
                threads: threads.min(processors),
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
            let mut given = Given::read(args, &MEASURE)?;
            let (choose, clock_all_alike) =
                (given.is_set("--choose"), given.is_set(CLOCK_ALL_ALIKE));
            if choose && clock_all_alike {
                return Err(UsageError::NoRuleOnAnotherClock);
            }
            let bent = match given.optional("--bends") {
                Some(bends) => Some(BentArgs {
                    bends: PathBuf::from(bends),
                    rule: PathBuf::from(given.needed("--rule")?),
                }),
                None => match given.optional("--rule") {
                    Some(_) => return Err(UsageError::MissingWhatIfFlag("--bends")),
                    None => None,
                },
            };
            Ok(WhatIfArgs::Measure(MeasureArgs {
                folders: given.folders()?,
                underlying: given.index(&[Index::Nifty])?,
                choose,
                clock_all_alike,
                dials_remember: given.is_set(DIALS_REMEMBER),
                bent,
                finer: given.is_set(FINER),
                follow: given.is_set(FOLLOW),
            }))
        }
        Some("time") => {
            let mut given = Given::read(args, &TIME)?;
            Ok(WhatIfArgs::Time(TimeArgs {
                folders: given.folders()?,
                underlying: given.index(&TIMED)?,
                bends: given.optional("--bends").map(PathBuf::from),
                finer: given.is_set(FINER),
            }))
        }
        Some("bend") => {
            let mut given = Given::read(args, &BEND)?;
            Ok(WhatIfArgs::Bend(BendArgs {
                folders: given.folders()?,
                underlying: given.index(&[Index::Nifty])?,
                finer: given.is_set(FINER),
            }))
        }
        Some("peak") => {
            let mut given = Given::read(args, &PEAK)?;
            Ok(WhatIfArgs::Peak(PeakArgs {
                folders: given.folders()?,
                rule: PathBuf::from(given.needed("--rule")?),
            }))
        }
        Some("later") => {
            let mut given = Given::read(args, &LATER)?;
            Ok(WhatIfArgs::Later(LaterArgs {
                folders: given.folders()?,
                rule: PathBuf::from(given.needed("--rule")?),
                finer: given.is_set(FINER),
                ceiling: given.is_set(CEILING),
            }))
        }
        Some("early") => early::parsed(args).map(WhatIfArgs::Early),
        Some("redraw") => Ok(WhatIfArgs::Redraw(Given::read(args, &REDRAW)?.redraw()?)),
        Some("shares") => {
            let mut given = Given::read(args, &[WEIGHTS, MEMBERS])?;
            Ok(WhatIfArgs::Shares(given.shares()?))
        }
        Some("paths") => Ok(WhatIfArgs::Paths(Given::read(args, &PATHS)?.paths()?)),
        Some("laid") => laid::parsed(args).map(WhatIfArgs::Laid),
        Some("levels") => levels::parsed(args).map(WhatIfArgs::Levels),
        Some("past") => Ok(WhatIfArgs::Past(Given::read(args, &[])?.folders()?)),
        Some("spreads") => {
            let mut given = Given::read(args, &SPREADS)?;
            Ok(WhatIfArgs::Spreads(SpreadsArgs {
                folders: given.folders()?,
                archive: PathBuf::from(given.needed("--archive")?),
                underlying: given.index(&[Index::Nifty])?,
            }))
        }
        Some("exam") => {
            let mut given = Given::read(args, &EXAM)?;
            let folders = given.folders()?;
            let name = given.needed("--question")?;
            let question = Question::from_name(&name).filter(|question| ASKED.contains(question));
            let question = question.ok_or(UsageError::NotAQuestion(name))?;
            let archive = match question {
                Question::RuleQuotes => Some(PathBuf::from(given.needed("--archive")?)),
                _ => match given.optional("--archive") {
                    Some(_) => return Err(UsageError::UnknownFlag("--archive".to_string())),
                    None => None,
                },
            };
            let rule = PathBuf::from(given.needed("--rule")?);
            let open = given.is_set("--open");
            let openings = match open {
                true => Some(given.needed("--openings")?),
                false => given.optional("--openings"),
            };
            Ok(WhatIfArgs::Exam(ExamArgs {
                folders,
                question,
                rule,
                archive,
                openings: openings.map(PathBuf::from),
                open,
            }))
        }
        Some(other) => Err(UsageError::UnknownWhatIf(other.to_string())),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/cli_whatif.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/app/cli_whatif_redraw.rs"]
mod redraw_tests;
