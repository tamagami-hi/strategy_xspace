use crate::admin_rows::{AdminRows, read_admin_rows};
use crate::check::{COMPLETE, REFUSED, USAGE_ERROR};
use crate::check_run_report::{Adjustment, LargestDay, Refused, Report, Timing, Viewed};
use crate::cli::{RunArgs, USAGE};
use crate::register::peak_rss_kib;
use ssp_core::adjust::view::{Run, Stored, adjust};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{INDICES, Underlying};
use ssp_core::backtest::days::column_of;
use ssp_core::backtest::input::{
    AdminRows as RunTables, DAY_BUDGET_BYTES, FillModel, Progress, RunFields,
};
use ssp_core::backtest::matrix;
use ssp_core::backtest::session::traded_underlying;
use ssp_core::backtest::{Accepted, Extras, RunInput, RunSummary, run_with};
use ssp_core::calendar::days::index_days;
use ssp_core::catalogue::build::{Inputs, Query, build_catalogue};
use ssp_core::costs::charges::Tables;
use ssp_core::metrics::report::{Metrics, UNVERIFIED_RATES};
use ssp_core::metrics::value::Value as MetricValue;
use ssp_core::registry::log::{LOG_FILE, read_log};
use ssp_core::registry::table::Registry;
use ssp_core::results::daily::{DAILY_FILE, DailyRow};
use ssp_core::results::equity::{EQUITY_FILE, EquityPoint};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::settings::Settings;
use ssp_core::results::table::read_table;
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::results::view::StrategyVersion;
use ssp_core::spec::document::Document;
use ssp_core::spec::series::{DataMode, columns};
use ssp_core::spec::validate::validate;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const RUN_FOLDER: &str = "run";

struct Given {
    document: Document,
    strategy: StrategyVersion,
    rows: AdminRows,
    registry: Registry,
    settings: Option<Settings>,
}

pub fn run_check(args: &RunArgs, out: &mut impl Write) -> u8 {
    let started = Instant::now();
    let given = match given(args) {
        Ok(given) => given,
        Err(reason) => {
            eprintln!("ssp-app: {reason}\n{USAGE}");
            return USAGE_ERROR;
        }
    };
    let mut report = Report {
        archive: args.archive.display().to_string(),
        registry: args.registry.display().to_string(),
        strategy: args.strategy.display().to_string(),
        version: env!("CARGO_PKG_VERSION"),
        underlying: None,
        date_from: args.from.to_string(),
        date_to: args.to.to_string(),
        days_total: None,
        days_traded: None,
        left_out: Vec::new(),
        refused: None,
        base: None,
        adjustment: None,
        rows: None,
        unknown_charges: Default::default(),
        largest_day: None,
        day_budget_bytes: DAY_BUDGET_BYTES,
        timing: Timing::default(),
        peak_rss_kib: None,
    };
    if let Err(refused) = checked(args, &given, &mut report) {
        tracing::error!("check run: {}", refused.message);
        report.refused = Some(refused);
    }
    report.peak_rss_kib = peak_rss_kib();
    report.timing.wall_ms = millis(started.elapsed());
    if let Err(error) = write_report(&report, out) {
        tracing::error!("check run: the report could not be written: {error}");
        return REFUSED;
    }
    summarise(&report);
    if report.refused.is_none() {
        COMPLETE
    } else {
        REFUSED
    }
}

fn given(args: &RunArgs) -> Result<Given, String> {
    for (flag, folder) in [("--registry", &args.registry), ("--out", &args.out)] {
        if !folder.is_dir() {
            return Err(format!(
                "the {flag} folder {} does not exist",
                folder.display()
            ));
        }
    }
    let run = args.out.join(RUN_FOLDER);
    if run.exists() {
        return Err(format!(
            "{} already exists: check run writes a new one",
            run.display()
        ));
    }
    let text = read(&args.strategy)?;
    let validation = validate(&text);
    let Some(document) = validation.document else {
        let codes: Vec<String> = validation
            .issues
            .iter()
            .map(|issue| format!("{} at {}", issue.code, issue.path))
            .collect();
        let file = args.strategy.display();
        return Err(format!(
            "{file} is no valid strategy document: {}",
            codes.join(", ")
        ));
    };
    let name = args
        .strategy
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let settings =
        match &args.adjustment {
            None => None,
            Some(path) => Some(serde_json::from_str(&read(path)?).map_err(|error| {
                format!("{} is no adjustment's settings: {error}", path.display())
            })?),
        };
    Ok(Given {
        document,
        strategy: StrategyVersion {
            strategy_id: format!("file:{name}"),
            version: 1,
        },
        rows: read_admin_rows(&args.admin)?,
        registry: registry_of(&args.registry)?,
        settings,
    })
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("could not read {}: {error}", path.display()))
}

fn registry_of(folder: &Path) -> Result<Registry, String> {
    let log = folder.join(LOG_FILE);
    match fs::read(&log) {
        Ok(bytes) => Ok(read_log(&bytes).registry),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Registry::default()),
        Err(error) => Err(format!("could not read {}: {error}", log.display())),
    }
}

fn checked(args: &RunArgs, given: &Given, report: &mut Report) -> Result<(), Refused> {
    let refused = |error| Refused::of(&error);
    let (underlying, _) = traded_underlying(&given.document).map_err(refused)?;
    report.underlying = Some(underlying.name().to_string());
    let running = Instant::now();
    let (summary, folder) = ran(args, given)?;
    report.timing.run_ms = Some(millis(running.elapsed()));
    report.days_total = Some(summary.days_total);
    report.days_traded = Some(summary.days_traded);
    report.left_out = summary.left_out.clone();
    report.rows = Some(summary.rows.clone());
    report.unknown_charges = summary.unknown_charges.clone();
    let stored = Files::read(&folder)?;
    if let Some(settings) = &given.settings {
        let adjusting = Instant::now();
        let metrics = adjusted(given, &summary.metrics, &stored, settings)?;
        report.timing.adjust_ms = Some(millis(adjusting.elapsed()));
        report.adjustment = Some(Adjustment {
            settings: settings.clone(),
            metrics,
        });
    }
    report.base = Some(Viewed {
        metrics: summary.metrics,
    });
    let measuring = Instant::now();
    report.largest_day = largest_day(&args.archive, underlying, &given.document, &stored.days)?;
    report.timing.measure_ms = Some(millis(measuring.elapsed()));
    Ok(())
}

fn ran(args: &RunArgs, given: &Given) -> Result<(RunSummary, PathBuf), Refused> {
    let days = if args.archive.join(INDICES).is_dir() {
        index_days(&args.archive).map_err(|error| Refused::other("archive", error.to_string()))?
    } else {
        Vec::new()
    };
    let rows = &given.rows;
    let inputs = Inputs {
        days: &days,
        registry: &given.registry,
        lot_sizes: &rows.lot_sizes,
        charges: &rows.charges,
        sessions: &rows.sessions,
    };
    let fields = RunFields {
        date_from: args.from,
        date_to: args.to,
        data_mode: DataMode::PerSecond,
        bar_timeframe: None,
        fill_model: FillModel::NextTouch,
        capital_paise: None,
        include_untrusted_days: false,
    };
    let query = Query {
        from: Some(fields.date_from),
        to: Some(fields.date_to),
        include_untrusted_days: fields.include_untrusted_days,
    };
    let catalogue = build_catalogue(&inputs, &query, now_ms());
    let written = |error: io::Error| Refused::other("results", error.to_string());
    let partial = PartialFolder::create(&args.out, RUN_FOLDER).map_err(written)?;
    let input = RunInput {
        document: &given.document,
        strategy: &given.strategy,
        fields,
        brokerage: None,
        archive: &args.archive,
        registry: &given.registry,
        tables: RunTables {
            sessions: &rows.sessions,
            lot_sizes: &rows.lot_sizes,
            charges: &rows.charges,
        },
        catalogue: &catalogue,
        folder: partial.path(),
        store: None,
    };
    let mut progress = |step: &Progress| {
        tracing::info!("check run: {} of {} days", step.days_done, step.days_total);
    };
    let extras = Extras {
        accepted: Accepted::default(),
        risk_free_rates: &rows.rates,
        market_rows: &[],
    };
    match run_with(&input, &extras, &mut progress, &AtomicBool::new(false)) {
        Ok(summary) => {
            let folder = partial.finish().map_err(written)?;
            Ok((summary, folder))
        }
        Err(error) => {
            if let Err(removed) = fs::remove_dir_all(partial.path()) {
                tracing::warn!("check run: the partial folder stayed: {removed}");
            }
            Err(Refused::of(&error))
        }
    }
}

struct Files {
    fills: Vec<Fill>,
    trades: Vec<Trade>,
    days: Vec<DailyRow>,
    equity: Vec<EquityPoint>,
}

impl Files {
    fn read(folder: &Path) -> Result<Self, Refused> {
        let refused =
            |error: ssp_core::results::ResultsError| Refused::other("results", error.to_string());
        Ok(Self {
            fills: read_table(&folder.join(FILLS_FILE)).map_err(refused)?,
            trades: read_table(&folder.join(TRADES_FILE)).map_err(refused)?,
            days: read_table(&folder.join(DAILY_FILE)).map_err(refused)?,
            equity: read_table(&folder.join(EQUITY_FILE)).map_err(refused)?,
        })
    }
}

fn adjusted(
    given: &Given,
    base: &Metrics,
    stored: &Files,
    settings: &Settings,
) -> Result<Metrics, Refused> {
    let (_, exchange) = traded_underlying(&given.document).map_err(|error| Refused::of(&error))?;
    let kind = matrix::kind(&given.document).map_err(|error| Refused::of(&error))?;
    let run = Run {
        exchange,
        kind,
        tables: Tables {
            charges: &given.rows.charges,
            plan: None,
        },
        unverified_rates: base.labels.iter().any(|label| label == UNVERIFIED_RATES),
        capital_paise: None,
        risk_free_rates: Vec::new(),
        strategy: given.strategy.clone(),
    };
    let stored = Stored {
        fills: &stored.fills,
        trades: &stored.trades,
        days: &stored.days,
        equity: &stored.equity,
    };
    Ok(adjust(&stored, settings, &run).metrics)
}

fn largest_day(
    archive: &Path,
    underlying: Underlying,
    document: &Document,
    days: &[DailyRow],
) -> Result<Option<LargestDay>, Refused> {
    let wanted: Vec<_> = columns(document).into_iter().map(column_of).collect();
    let mut largest: Option<LargestDay> = None;
    for day in days.iter().filter(|day| !day.status.is_gap()) {
        let opened = DayColumns::open(archive, underlying, day.date, &wanted)
            .map_err(|error| Refused::other("archive", format!("{}: {error}", day.date)))?;
        let bytes = opened.heap_bytes();
        if largest.is_none_or(|found| bytes > found.bytes) {
            largest = Some(LargestDay {
                date: day.date,
                bytes,
            });
        }
    }
    Ok(largest)
}

fn write_report(report: &Report, out: &mut impl Write) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, report)?;
    writeln!(out)?;
    out.flush()
}

fn summarise(report: &Report) {
    let underlying = report.underlying.as_deref().unwrap_or("?");
    let net = |metrics: Option<&Metrics>| match metrics.and_then(|metrics| metrics.net_pnl.value) {
        Some(MetricValue::Whole(paise)) => paise.to_string(),
        Some(MetricValue::Real(paise)) => format!("{paise:.0}"),
        None => "unknown".to_string(),
    };
    let largest = report.largest_day.map_or_else(
        || "none".to_string(),
        |day| format!("{} {} bytes", day.date, day.bytes),
    );
    let peak = report
        .peak_rss_kib
        .map_or_else(|| "unmeasured".to_string(), |kib| kib.to_string());
    tracing::info!(
        "check run: {underlying} {} to {}, {} days ({} traded, {} left out), net P&L {} paise \
         base, {} adjusted; largest day {largest}; peak RSS {peak} KiB; {:.0} ms{}",
        report.date_from,
        report.date_to,
        report.days_total.unwrap_or(0),
        report.days_traded.unwrap_or(0),
        report.left_out.len(),
        net(report.base.as_ref().map(|base| &base.metrics)),
        net(report.adjustment.as_ref().map(|adjusted| &adjusted.metrics)),
        report.timing.wall_ms,
        report
            .refused
            .as_ref()
            .map_or_else(String::new, |refused| format!(
                "; refused: {}",
                refused.code
            )),
    );
}

fn now_ms() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(now.as_millis()).unwrap_or(u64::MAX)
}

fn millis(time: Duration) -> f64 {
    (time.as_secs_f64() * 1e6).round() / 1e3
}
