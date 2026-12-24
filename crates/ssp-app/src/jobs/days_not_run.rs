use crate::jobs::builder::text;
use serde::{Deserialize, Serialize};
use ssp_core::backtest::not_run::{DAYS_NOT_RUN_FILE, NotRun};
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

pub(crate) fn read(folder: &Path) -> Result<Vec<NotRun>, String> {
    let path = folder.join(DAYS_NOT_RUN_FILE);
    match path.is_file() {
        true => read_json::<Kept>(&path).map_err(text).map(|kept| kept.left),
        false => Ok(Vec::new()),
    }
}
