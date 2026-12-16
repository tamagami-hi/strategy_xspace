use crate::admin::fresh_start::FreshStart;
use sqlx::PgPool;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use uuid::Uuid;

pub(crate) struct Rows {
    runs: HashSet<Uuid>,
    sweeps: HashSet<Uuid>,
    analyses: HashSet<Uuid>,
    trials: HashSet<Uuid>,
}

#[derive(Clone, Copy)]
enum Found {
    Run,
    Partial,
    Sweep,
    Analysis,
    Trial,
}

impl Rows {
    pub(crate) async fn read(pool: &PgPool) -> sqlx::Result<Self> {
        Ok(Self {
            runs: ids(pool, "select id from runs").await?,
            sweeps: ids(pool, "select id from sweeps").await?,
            analyses: ids(pool, "select id from analyses").await?,
            trials: ids(pool, "select id from trial_ledger").await?,
        })
    }

    fn names(&self, found: Found, id: Uuid) -> bool {
        match found {
            Found::Run | Found::Partial => self.runs.contains(&id),
            Found::Sweep => self.sweeps.contains(&id),
            Found::Analysis => self.analyses.contains(&id),
            Found::Trial => self.trials.contains(&id),
        }
    }
}

async fn ids(pool: &PgPool, query: &'static str) -> sqlx::Result<HashSet<Uuid>> {
    let found: Vec<Uuid> = sqlx::query_scalar(query).fetch_all(pool).await?;
    Ok(found.into_iter().collect())
}

fn entries(folder: &Path) -> io::Result<Vec<(String, std::path::PathBuf)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        found.push((
            entry.file_name().to_string_lossy().into_owned(),
            entry.path(),
        ));
    }
    found.sort();
    Ok(found)
}

fn named(name: &str, prefix: &str, suffix: &str) -> Option<Uuid> {
    let inner = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
    Uuid::parse_str(inner).ok()
}

fn of(folder: &str, name: &str) -> Option<(Found, Uuid)> {
    match folder {
        "runs" => named(name, "", "")
            .map(|id| (Found::Run, id))
            .or_else(|| named(name, ".", ".partial").map(|id| (Found::Partial, id))),
        "sweeps" => named(name, "", "").map(|id| (Found::Sweep, id)),
        "analyses" => named(name, "", "").map(|id| (Found::Analysis, id)),
        "trials" => named(name, "", ".parquet").map(|id| (Found::Trial, id)),
        _ => None,
    }
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path)?.is_dir() {
        true => fs::remove_dir_all(path),
        false => fs::remove_file(path),
    }
}

fn counted(counts: &mut FreshStart, found: Found) {
    let count = match found {
        Found::Run => &mut counts.runs_removed,
        Found::Partial => &mut counts.partials_removed,
        Found::Sweep => &mut counts.sweeps_removed,
        Found::Analysis => &mut counts.analyses_removed,
        Found::Trial => &mut counts.trials_removed,
    };
    *count += 1;
}

pub(crate) fn removed(data: &Path, rows: &Rows, counts: &mut FreshStart) -> io::Result<()> {
    let users = data.join("users");
    if !users.is_dir() {
        return Ok(());
    }
    let left = |path: &Path, counts: &mut FreshStart| {
        let relative = path.strip_prefix(data).unwrap_or(path);
        counts.left.push(relative.display().to_string());
    };
    for (owner, owner_path) in entries(&users)? {
        if Uuid::parse_str(&owner).is_err() || !owner_path.is_dir() {
            left(&owner_path, counts);
            continue;
        }
        for (folder, folder_path) in entries(&owner_path)? {
            if folder == ".deleted" && folder_path.is_dir() {
                for (_, path) in entries(&folder_path)? {
                    remove(&path)?;
                    counts.deleted_removed += 1;
                }
                continue;
            }
            if !matches!(folder.as_str(), "runs" | "sweeps" | "analyses" | "trials")
                || !folder_path.is_dir()
            {
                left(&folder_path, counts);
                continue;
            }
            for (name, path) in entries(&folder_path)? {
                match of(&folder, &name) {
                    Some((found, id)) if rows.names(found, id) => counts.kept_by_row += 1,
                    Some((found, _)) => {
                        remove(&path)?;
                        counted(counts, found);
                    }
                    None => left(&path, counts),
                }
            }
        }
    }
    Ok(())
}
