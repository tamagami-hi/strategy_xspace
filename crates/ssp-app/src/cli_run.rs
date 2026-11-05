use crate::cli::{UsageError, date, once, value_of};
use std::path::PathBuf;
use time::Date;

const ATTRIBUTION: &str = "--attribution";
const RUN_PATHS: [&str; 8] = [
    "--archive",
    "--registry",
    "--admin",
    "--strategy",
    "--out",
    "--adjustment",
    "--data",
    "--cache",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunArgs {
    pub archive: PathBuf,
    pub registry: PathBuf,
    pub admin: PathBuf,
    pub strategy: PathBuf,
    pub from: Date,
    pub to: Date,
    pub out: PathBuf,
    pub adjustment: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub attribution: bool,
}

pub(crate) fn parse_run(mut args: impl Iterator<Item = String>) -> Result<RunArgs, UsageError> {
    let mut paths: [Option<PathBuf>; 8] = Default::default();
    let (mut from, mut to, mut attribution) = (None, None, None);
    while let Some(flag) = args.next() {
        if flag == ATTRIBUTION {
            once(&mut attribution, true, ATTRIBUTION)?;
            continue;
        }
        let Some(at) = RUN_PATHS.iter().position(|name| *name == flag) else {
            let name = match flag.as_str() {
                "--from" => "--from",
                "--to" => "--to",
                _ => return Err(UsageError::UnknownFlag(flag)),
            };
            let value = date(name, value_of(&mut args, name)?)?;
            once(
                if name == "--from" { &mut from } else { &mut to },
                value,
                name,
            )?;
            continue;
        };
        let name = RUN_PATHS[at];
        let value = value_of(&mut args, name)?;
        once(&mut paths[at], PathBuf::from(value), name)?;
    }
    let [
        archive,
        registry,
        admin,
        strategy,
        out,
        adjustment,
        data,
        cache,
    ] = paths;
    let needed =
        |path: Option<PathBuf>, at: usize| path.ok_or(UsageError::MissingRunFlag(RUN_PATHS[at]));
    let (archive, registry, admin, strategy) = (
        needed(archive, 0)?,
        needed(registry, 1)?,
        needed(admin, 2)?,
        needed(strategy, 3)?,
    );
    let from = from.ok_or(UsageError::MissingRunFlag("--from"))?;
    let to = to.ok_or(UsageError::MissingRunFlag("--to"))?;
    let out = needed(out, 4)?;
    if from > to {
        return Err(UsageError::FromAfterTo { from, to });
    }
    Ok(RunArgs {
        archive,
        registry,
        admin,
        strategy,
        from,
        to,
        out,
        adjustment,
        data,
        cache,
        attribution: attribution.unwrap_or(false),
    })
}
