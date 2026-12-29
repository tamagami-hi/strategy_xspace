use crate::cli::{UsageError, date};
use crate::cli_whatif::{Folders, Given, bad};
use ssp_core::whatif::behind::Form;
use ssp_core::whatif::judging::form_named;
use ssp_core::whatif::lock::Question;
use ssp_core::whatif::parts::Part;
use std::path::PathBuf;
use time::macros::format_description;
use time::{Date, Time};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedrawArgs {
    pub folders: Folders,
    pub past: PathBuf,
    pub rule: PathBuf,
    pub day: Date,
    pub minutes: Vec<Time>,
    pub archive: Option<PathBuf>,
    pub recent: Option<PathBuf>,
    pub paths: Option<usize>,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathsArgs {
    pub folders: Folders,
    pub past: PathBuf,
    pub rule: PathBuf,
    pub days: Vec<Date>,
    pub parts: Vec<Part>,
    pub variant: Option<Form>,
    pub paths: usize,
    pub seed: u64,
    pub exam: Option<PathsExam>,
    pub events: Option<PathBuf>,
    pub shares: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharesArgs {
    pub folders: Folders,
    pub weights: PathBuf,
    pub members: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathsExam {
    pub question: Question,
    pub answered: PathBuf,
    pub openings: Option<PathBuf>,
    pub open: bool,
}

pub(crate) const REDRAW: [&str; 8] = [
    "--past",
    "--rule",
    "--day",
    MINUTES,
    "--archive",
    "--recent",
    "--paths",
    "--seed",
];
const MANY: usize = 2_000;
const MOST_PATHS: usize = 20_000;
const SEED: u64 = 1;
pub(crate) const PATHS: [&str; 13] = [
    "--past",
    "--rule",
    DAYS,
    PARTS,
    VARIANT,
    "--paths",
    "--seed",
    "--question",
    ANSWERED,
    "--openings",
    "--open",
    EVENTS,
    SHARES,
];
pub(crate) const ANSWERED: &str = "--answered";
pub(crate) const MINUTES: &str = "--minutes";
pub(crate) const EVENTS: &str = "--events";
pub(crate) const SHARES: &str = "--shares";
pub(crate) const WEIGHTS: &str = "--weights";
pub(crate) const MEMBERS: &str = "--members";
pub(crate) const DAYS: &str = "--days";
pub(crate) const PARTS: &str = "--parts";
pub(crate) const VARIANT: &str = "--variant";

impl Given {
    fn minutes(&mut self) -> Result<Vec<Time>, UsageError> {
        let value = self.needed(MINUTES)?;
        let form = format_description!("[hour]:[minute]");
        let each = value.split(',').map(|minute| Time::parse(minute, form));
        let each: Result<Vec<Time>, _> = each.collect();
        each.map_err(|_| bad(MINUTES, value))
    }

    pub(crate) fn redraw(&mut self) -> Result<RedrawArgs, UsageError> {
        let paths = self.many()?;
        Ok(RedrawArgs {
            folders: self.folders()?,
            past: PathBuf::from(self.needed("--past")?),
            rule: PathBuf::from(self.needed("--rule")?),
            day: date("--day", self.needed("--day")?)?,
            minutes: self.minutes()?,
            archive: self.optional("--archive").map(PathBuf::from),
            recent: self.optional("--recent").map(PathBuf::from),
            paths,
            seed: self.number("--seed", SEED)?,
        })
    }

    fn many(&mut self) -> Result<Option<usize>, UsageError> {
        let Some(asked) = self.optional("--paths") else {
            return Ok(None);
        };
        let paths = asked.parse().ok();
        let paths = paths.filter(|paths| (1..=MOST_PATHS).contains(paths));
        paths.map(Some).ok_or_else(|| bad("--paths", asked))
    }

    fn named<T>(
        &mut self,
        flag: &'static str,
        read: impl Fn(&str) -> Option<T>,
    ) -> Result<Vec<T>, UsageError> {
        let Some(value) = self.optional(flag) else {
            return Ok(Vec::new());
        };
        let each: Option<Vec<T>> = value.split(',').map(read).collect();
        each.ok_or_else(|| bad(flag, value))
    }

    fn paths_exam(&mut self) -> Result<Option<PathsExam>, UsageError> {
        let Some(name) = self.optional("--question") else {
            return Ok(None);
        };
        let question = Question::from_name(&name);
        let question = question.filter(|question| *question == Question::Paths2024);
        let question = question.ok_or(UsageError::NotAQuestion(name))?;
        let open = self.is_set("--open");
        let openings = match open {
            true => Some(self.needed("--openings")?),
            false => self.optional("--openings"),
        };
        Ok(Some(PathsExam {
            question,
            answered: PathBuf::from(self.needed(ANSWERED)?),
            openings: openings.map(PathBuf::from),
            open,
        }))
    }

    pub(crate) fn shares(&mut self) -> Result<SharesArgs, UsageError> {
        Ok(SharesArgs {
            folders: self.folders()?,
            weights: PathBuf::from(self.needed(WEIGHTS)?),
            members: PathBuf::from(self.needed(MEMBERS)?),
        })
    }

    pub(crate) fn paths(&mut self) -> Result<PathsArgs, UsageError> {
        let exam = self.paths_exam()?;
        let paths = self.many()?.unwrap_or(MANY);
        let days = self.named(DAYS, |day| date(DAYS, day.to_string()).ok())?;
        let parts = self.named(PARTS, Part::from_name)?;
        let variant = self.optional(VARIANT);
        let variant = variant.map(|name| form_named(&name).ok_or_else(|| bad(VARIANT, name)));
        let variant = variant.transpose()?;
        if days.is_empty() && (variant.is_some() || !parts.is_empty()) {
            return Err(UsageError::MissingWhatIfFlag(DAYS));
        }
        if exam.is_some() && !days.is_empty() {
            return Err(UsageError::UnknownFlag(DAYS.to_string()));
        }
        Ok(PathsArgs {
            folders: self.folders()?,
            past: PathBuf::from(self.needed("--past")?),
            rule: PathBuf::from(self.needed("--rule")?),
            days,
            parts: match parts.is_empty() {
                true => Part::ALL.to_vec(),
                false => parts,
            },
            variant,
            paths,
            seed: self.number("--seed", SEED)?,
            exam,
            events: self.optional(EVENTS).map(PathBuf::from),
            shares: self.optional(SHARES).map(PathBuf::from),
        })
    }
}
