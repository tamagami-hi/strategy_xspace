use crate::jobs::builder::text;
use serde::{Deserialize, Serialize};
use ssp_core::backtest::not_run::{DAYS_NOT_RUN_FILE, NotRun, Reason};
use ssp_core::results::json::{read_json, write_json};
use std::path::Path;

#[derive(Serialize, Deserialize)]
struct Kept {
    left: Vec<NotRun>,
}

pub(crate) fn keep(folder: &Path, left: &[NotRun]) -> Result<(), String> {
    let kept = Kept {
        left: left.to_vec(),
    };
    match left.is_empty() {
        true => Ok(()),
        false => write_json(&folder.join(DAYS_NOT_RUN_FILE), &kept).map_err(text),
    }
}

pub(crate) fn read(folder: &Path) -> Vec<NotRun> {
    let path = folder.join(DAYS_NOT_RUN_FILE);
    if !path.exists() {
        return Vec::new();
    }
    match read_json::<Kept>(&path) {
        Ok(kept) => kept.left,
        Err(error) => {
            tracing::warn!("{} could not be read: {error}", path.display());
            vec![NotRun {
                reason: Reason::Unread,
                detail: format!(
                    "the list of the days this run left out could not be read: {error}"
                ),
                dates: Vec::new(),
            }]
        }
    }
}
