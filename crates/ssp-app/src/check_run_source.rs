use crate::catalogue::on_candle_files;
use crate::check_run::Given;
use crate::check_run_report::Refused;
use crate::cli::RunArgs;
use crate::cli_run::CandleArgs;
use ssp_core::archive::layout::INDICES;
use ssp_core::backtest::input::{FillModel, Progress, RunFields};
use ssp_core::backtest::{
    Extras, HybridRun, Prefer, RunError, RunInput, RunSummary, run_hybrid, run_on_candles, run_with,
};
use ssp_core::calendar::days::index_days;
use ssp_core::candles::names::Timeframe;
use ssp_core::catalogue::build::{Inputs, Query, build_catalogue};
use ssp_core::catalogue::candles::CandleInputs;
use ssp_core::catalogue::object::Catalogue;
use ssp_core::results::settings::SpecialSessions;
use ssp_core::spec::series::{BarTimeframe, DataMode};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn mode_of(args: &RunArgs) -> DataMode {
    match (&args.candles, args.hybrid) {
        (None, _) => DataMode::PerSecond,
        (Some(_), false) => DataMode::Ohlc,
        (Some(_), true) => DataMode::Hybrid,
    }
}

pub(crate) fn fields_of(args: &RunArgs) -> RunFields {
    let mode = mode_of(args);
    RunFields {
        date_from: args.from,
        date_to: args.to,
        data_mode: mode,
        bar_timeframe: (mode != DataMode::PerSecond).then_some(BarTimeframe::M1),
        fill_model: match mode {
            DataMode::Ohlc => FillModel::NextBarOpen,
            DataMode::PerSecond | DataMode::Hybrid => FillModel::NextTouch,
        },
        fill_delay_seconds: None,
        capital_paise: None,
        benchmark_sharpe: None,
        include_untrusted_days: false,
        special_sessions: SpecialSessions::Include,
    }
}

pub(crate) struct Catalogues {
    pub(crate) run: Catalogue,
    minutes: Option<Catalogue>,
}

pub(crate) fn catalogues_of(
    args: &RunArgs,
    given: &Given,
    query: &Query,
) -> Result<Catalogues, Refused> {
    let on_candles = |on| candle_catalogue(on, given, query);
    match (mode_of(args), &args.candles) {
        (DataMode::Ohlc, Some(on)) => Ok(Catalogues {
            run: on_candles(on)?,
            minutes: None,
        }),
        (DataMode::Hybrid, Some(on)) => Ok(Catalogues {
            run: archive_catalogue(args, given, query)?,
            minutes: Some(on_candles(on)?),
        }),
        _ => Ok(Catalogues {
            run: archive_catalogue(args, given, query)?,
            minutes: None,
        }),
    }
}

fn candle_catalogue(on: &CandleArgs, given: &Given, query: &Query) -> Result<Catalogue, Refused> {
    let rows = &given.rows;
    let inputs = CandleInputs {
        root: &on.root,
        timeframe: Timeframe::MINUTE,
        lot_sizes: &rows.lot_sizes,
        charges: &rows.charges,
        sessions: &rows.sessions,
    };
    on_candle_files(&inputs, &given.document.underlying, query, now_ms())
        .map_err(|message| Refused::other("unsupported", message))
}

fn archive_catalogue(args: &RunArgs, given: &Given, query: &Query) -> Result<Catalogue, Refused> {
    let rows = &given.rows;
    let days = if args.archive.join(INDICES).is_dir() {
        index_days(&args.archive).map_err(|error| Refused::other("archive", error.to_string()))?
    } else {
        Vec::new()
    };
    let inputs = Inputs {
        days: &days,
        registry: &given.registry,
        lot_sizes: &rows.lot_sizes,
        charges: &rows.charges,
        sessions: &rows.sessions,
    };
    Ok(build_catalogue(&inputs, query, now_ms()))
}

pub(crate) fn walked(
    args: &RunArgs,
    (input, catalogues): (&RunInput<'_>, &Catalogues),
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    let Some(on) = &args.candles else {
        return run_with(input, extras, progress, stop);
    };
    let candles = on.candles.on(&on.root, None);
    match &catalogues.minutes {
        None => run_on_candles(input, &candles, extras, progress, stop),
        Some(candle_catalogue) => {
            let hybrid = HybridRun {
                candles,
                candle_catalogue,
                prefer: Prefer::Seconds,
            };
            run_hybrid(input, &hybrid, extras, progress, stop)
        }
    }
}

fn now_ms() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(now.as_millis()).unwrap_or(u64::MAX)
}
