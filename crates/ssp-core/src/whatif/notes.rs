use crate::whatif::answered::Method;
use crate::whatif::days::Index;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub const NOTES_FILE: &str = "notes.json";
const MOST: usize = 12;
const LONGEST: usize = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum About {
    Paths,
    Straddle,
    NearOptions,
    FarOptions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub about: About,
    pub days_left: Option<Vec<usize>>,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notes {
    pub underlying: String,
    pub method: Method,
    pub notes: Vec<Note>,
}

impl Notes {
    pub fn read(folder: &Path, index: Index, method: Method) -> Result<Vec<Note>, String> {
        let path = folder.join(NOTES_FILE);
        let named = |error: String| format!("{}: {error}", path.display());
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(named(error.to_string())),
        };
        let held: Self =
            serde_json::from_slice(&bytes).map_err(|error| named(error.to_string()))?;
        let fits = |note: &Note| (1..=LONGEST).contains(&note.words.trim().chars().count());
        if held.notes.len() > MOST || !held.notes.iter().all(fits) {
            let asked = format!("at most {MOST} notes, each of 1 to {LONGEST} letters");
            return Err(named(asked));
        }
        if held.underlying != index.name() || held.method != method {
            tracing::warn!("what if: the notes are of another method and are not shown");
            return Ok(Vec::new());
        }
        Ok(held.notes)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/notes.rs"]
mod tests;
