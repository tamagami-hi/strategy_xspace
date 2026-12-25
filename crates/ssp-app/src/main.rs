use ssp_app::admin::{console, fresh_start, stock_seed};
use ssp_app::check;
use ssp_app::check_candles;
use ssp_app::check_rates;
use ssp_app::check_run;
use ssp_app::check_scan;
use ssp_app::check_signature;
use ssp_app::check_span;
use ssp_app::check_store;
use ssp_app::check_whatif;
use ssp_app::cli::{self, Command, USAGE};
use ssp_app::config::AppConfig;
use std::process::ExitCode;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tracing_subscriber::EnvFilter;

#[cfg(all(feature = "jemalloc", feature = "mimalloc"))]
compile_error!("build ssp-app with one allocator feature: jemalloc or mimalloc");

#[cfg(feature = "jemalloc")]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let filter = std::env::var("SSP_LOG")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "info".to_string());
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(filter))
        .with_ansi(false)
        .with_writer(std::io::stderr)
        .init();
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned());
    match cli::parse(args) {
        Ok(Command::Serve) => serve(),
        Ok(Command::CheckDecode(args)) => {
            ExitCode::from(check::run_decode(&args, &mut std::io::stdout().lock()))
        }
        Ok(Command::CheckScan(args)) => {
            ExitCode::from(check_scan::run_scan(&args, &mut std::io::stdout().lock()))
        }
        Ok(Command::CheckRun(args)) => {
            ExitCode::from(check_run::run_check(&args, &mut std::io::stdout().lock()))
        }
        Ok(Command::CheckStore(args)) => {
            ExitCode::from(check_store::run_store(&args, &mut std::io::stdout().lock()))
        }
        Ok(Command::CheckSignature(args)) => ExitCode::from(check_signature::run_signature(
            &args,
            &mut std::io::stdout().lock(),
        )),
        Ok(Command::CheckSpan(args)) => {
            ExitCode::from(check_span::run_span(&args, &mut std::io::stdout().lock()))
        }
        Ok(Command::CheckCandles(args)) => ExitCode::from(check_candles::run_candles(
            &args,
            &mut std::io::stdout().lock(),
        )),
        Ok(Command::CheckRates(args)) => {
            ExitCode::from(check_rates::run_rates(&args, &mut std::io::stdout().lock()))
        }
        Ok(Command::CheckWhatIf(args)) => ExitCode::from(check_whatif::run_whatif(
            &args,
            &mut std::io::stdout().lock(),
        )),
        Ok(Command::AdminResetPassword) => {
            ExitCode::from(console::run_reset_password(&mut std::io::stdin().lock()))
        }
        Ok(Command::AdminSeedStockOptions) => ExitCode::from(stock_seed::run_seed_stock_options()),
        Ok(Command::AdminFreshStart) => ExitCode::from(fresh_start::run_fresh_start()),
        Err(error) => {
            eprintln!("ssp-app: {error}\n{USAGE}");
            ExitCode::from(check::USAGE_ERROR)
        }
    }
}

fn serve() -> ExitCode {
    let served = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(anyhow::Error::from)
        .and_then(|runtime| runtime.block_on(serve_until_stopped()));
    match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error:?}");
            ExitCode::FAILURE
        }
    }
}

async fn serve_until_stopped() -> anyhow::Result<()> {
    let config = AppConfig::from_lookup(|name| std::env::var(name).ok())?;
    let listener = TcpListener::bind(config.http_addr).await?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let shutdown = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
    };
    ssp_app::run(config, listener, shutdown).await
}
