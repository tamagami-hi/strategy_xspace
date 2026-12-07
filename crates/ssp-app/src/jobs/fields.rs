use crate::db::runs::RunRow;
use ssp_core::backtest::input::{FillModel, RunFields};
use ssp_core::results::settings::SpecialSessions;
use ssp_core::spec::series::{BarTimeframe, DataMode};

pub(crate) fn fields_of(run: &RunRow) -> Result<RunFields, String> {
    let named = |what: &str, value: &str| format!("the run's {what} {value} is not known");
    let timeframe = match run.bar_timeframe.as_deref() {
        None => None,
        Some(name) => Some(BarTimeframe::from_name(name).ok_or(named("bar_timeframe", name))?),
    };
    Ok(RunFields {
        date_from: run.date_from,
        date_to: run.date_to,
        data_mode: DataMode::from_name(&run.data_mode).ok_or(named("data_mode", &run.data_mode))?,
        bar_timeframe: timeframe,
        fill_model: FillModel::from_name(&run.fill_model)
            .ok_or(named("fill_model", &run.fill_model))?,
        fill_delay_seconds: run
            .fill_delay_seconds
            .map(|seconds| {
                u32::try_from(seconds)
                    .map_err(|_| named("fill_delay_seconds", &seconds.to_string()))
            })
            .transpose()?,
        capital_paise: run.capital_paise,
        benchmark_sharpe: run.benchmark_sharpe,
        include_untrusted_days: run.include_untrusted_days,
        special_sessions: SpecialSessions::from_name(&run.special_sessions)
            .ok_or(named("special_sessions", &run.special_sessions))?,
    })
}
