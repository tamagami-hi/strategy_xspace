use std::path::PathBuf;

const MINUTE_FOLDER: &str = "1MIN";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandleFiles {
    pub root: PathBuf,
}

impl CandleFiles {
    pub fn health(&self) -> &'static str {
        match std::fs::read_dir(self.root.join(MINUTE_FOLDER)) {
            Ok(_) => "ok",
            Err(_) => "unreadable",
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/candle_files.rs"]
mod tests;
