use crate::cli::{UsageError, date, once, value_of};
use crate::run_candles::{NEW_DELTA, RunCandles, delta_named, iv_named, path_named};
use ssp_core::backtest::Prefer;
use std::path::PathBuf;
use time::Date;

const ATTRIBUTION: &str = "--attribution";
const HYBRID: &str = "--hybrid";
const MINUTES_FIRST: &str = "--minutes-first";
const CANDLES: &str = "--candles";
const RUN_PATHS: [&str; 8] = [
    "--archive",
    "--admin",
    "--strategy",
    "--out",
    "--adjustment",
    "--data",
    "--cache",
    CANDLES,
];
const CANDLE_VALUES: [&str; 4] = ["--path", "--slippage-paise", "--iv", "--delta"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandleArgs {
    pub root: PathBuf,
    pub candles: RunCandles,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunArgs {
    pub archive: PathBuf,
    pub admin: PathBuf,
    pub strategy: PathBuf,
    pub from: Date,
    pub to: Date,
    pub out: PathBuf,
    pub adjustment: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub candles: Option<CandleArgs>,
    pub hybrid: bool,
    pub attribution: bool,
}

fn refused(flag: &'static str, value: &str) -> UsageError {
    UsageError::BadStoreValue {
        flag,
        value: value.to_string(),
    }
}

fn candles_of(
    root: Option<PathBuf>,
    values: [Option<String>; 4],
) -> Result<Option<CandleArgs>, UsageError> {
    let Some(root) = root else {
        return match values.iter().any(Option::is_some) {
            true => Err(UsageError::MissingRunFlag(CANDLES)),
            false => Ok(None),
        };
    };
    let [path, slippage, iv, delta] = values;
    let [path_flag, slippage_flag, iv_flag, delta_flag] = CANDLE_VALUES;
    let path = path.ok_or(UsageError::MissingRunFlag(path_flag))?;
    let slippage = slippage.ok_or(UsageError::MissingRunFlag(slippage_flag))?;
    let iv = match iv {
        None => None,
        Some(form) => Some(iv_named(&form).ok_or_else(|| refused(iv_flag, &form))?),
    };
    let delta = match delta {
        None => NEW_DELTA,
        Some(form) => delta_named(&form).ok_or_else(|| refused(delta_flag, &form))?,
    };
    Ok(Some(CandleArgs {
        root,
        candles: RunCandles {
            path: path_named(&path).ok_or_else(|| refused(path_flag, &path))?,
            slippage_paise: slippage
                .parse()
                .map_err(|_| refused(slippage_flag, &slippage))?,
            iv,
            delta,
            entry_iv: None,
            prefer: None,
        },
    }))
}

pub(crate) fn parse_run(mut args: impl Iterator<Item = String>) -> Result<RunArgs, UsageError> {
    let mut paths: [Option<PathBuf>; 8] = Default::default();
    let mut values: [Option<String>; 4] = Default::default();
    let (mut from, mut to, mut attribution, mut hybrid) = (None, None, None, None);
    let mut minutes_first = None;
    while let Some(flag) = args.next() {
        if flag == ATTRIBUTION {
            once(&mut attribution, true, ATTRIBUTION)?;
            continue;
        }
        if flag == HYBRID {
            once(&mut hybrid, true, HYBRID)?;
            continue;
        }
        if flag == MINUTES_FIRST {
            once(&mut minutes_first, true, MINUTES_FIRST)?;
            continue;
        }
        if let Some(at) = CANDLE_VALUES.iter().position(|name| *name == flag) {
            let name = CANDLE_VALUES[at];
            once(&mut values[at], value_of(&mut args, name)?, name)?;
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
        admin,
        strategy,
        out,
        adjustment,
        data,
        cache,
        candles,
    ] = paths;
    let needed =
        |path: Option<PathBuf>, at: usize| path.ok_or(UsageError::MissingRunFlag(RUN_PATHS[at]));
    let (archive, admin, strategy) = (needed(archive, 0)?, needed(admin, 1)?, needed(strategy, 2)?);
    let from = from.ok_or(UsageError::MissingRunFlag("--from"))?;
    let to = to.ok_or(UsageError::MissingRunFlag("--to"))?;
    let out = needed(out, 3)?;
    if from > to {
        return Err(UsageError::FromAfterTo { from, to });
    }
    let mut candles = candles_of(candles, values)?;
    let attribution = attribution.unwrap_or(false);
    let hybrid = hybrid.unwrap_or(false);
    if hybrid && candles.is_none() {
        return Err(UsageError::MissingRunFlag(CANDLES));
    }
    let first = match (hybrid, minutes_first.is_some()) {
        (false, true) => return Err(UsageError::MissingRunFlag(HYBRID)),
        (false, false) => None,
        (true, false) => Some(Prefer::Seconds),
        (true, true) => Some(Prefer::Minutes),
    };
    if let Some(on) = &mut candles {
        on.candles.prefer = first;
    }
    if attribution && candles.is_some() {
        return Err(UsageError::AttributionOnCandles);
    }
    Ok(RunArgs {
        archive,
        admin,
        strategy,
        from,
        to,
        out,
        adjustment,
        data,
        cache,
        candles,
        hybrid,
        attribution,
    })
}
