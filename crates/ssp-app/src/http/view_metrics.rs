use serde_json::Value;
use ssp_core::backtest::record::ANALYSIS_DIR;
use ssp_core::metrics::report::METRICS_FILE;
use ssp_core::results::json::{read_json, write_json};
use ssp_core::results::view::VIEW_DIR;
use std::path::Path;

pub(crate) enum Stored {
    Run,
    Adjustment(Option<Value>),
}

pub(crate) fn keep_metrics(run: &Path, view: &str, stored: Stored) {
    let folder = run.join(ANALYSIS_DIR).join(view).join(VIEW_DIR);
    let kept = folder.join(METRICS_FILE);
    if kept.exists() || !folder.exists() {
        return;
    }
    let partial = folder.join(format!(".{METRICS_FILE}.partial"));
    let metrics = match stored {
        Stored::Run => read_json::<Value>(&run.join(METRICS_FILE)).map_err(|e| e.to_string()),
        Stored::Adjustment(found) => found.ok_or_else(|| "its row holds no metrics".to_string()),
    };
    let written = metrics
        .and_then(|metrics| write_json(&partial, &metrics).map_err(|e| e.to_string()))
        .and_then(|()| std::fs::rename(&partial, &kept).map_err(|e| e.to_string()));
    if let Err(error) = written {
        tracing::warn!("analysis: the view {view} is analysed without its metrics: {error}");
    }
}
