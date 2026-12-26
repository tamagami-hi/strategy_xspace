use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct PartialFolder {
    partial: PathBuf,
    done: PathBuf,
    renamed: bool,
}

impl PartialFolder {
    pub fn create(parent: &Path, name: &str) -> io::Result<Self> {
        let done = parent.join(name);
        let partial = parent.join(format!(".{name}.partial"));
        refuse_finished(&done)?;
        fs::create_dir_all(parent)?;
        fs::create_dir(&partial).map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => io::Error::new(
                error.kind(),
                format!(
                    "{} stands: another run is writing it, or one was cut off; remove it once \
                     no run is writing",
                    partial.display()
                ),
            ),
            _ => error,
        })?;
        Ok(Self {
            partial,
            done,
            renamed: false,
        })
    }

    pub fn replace(parent: &Path, name: &str) -> io::Result<Self> {
        for leftover in [parent.join(format!(".{name}.partial")), parent.join(name)] {
            if leftover.exists() {
                fs::remove_dir_all(&leftover)?;
            }
        }
        Self::create(parent, name)
    }

    pub fn path(&self) -> &Path {
        &self.partial
    }

    pub fn finish(mut self) -> io::Result<PathBuf> {
        refuse_finished(&self.done)?;
        synced(&self.partial)?;
        fs::rename(&self.partial, &self.done)?;
        self.renamed = true;
        if let Some(parent) = self.done.parent() {
            File::open(parent)?.sync_all()?;
        }
        Ok(std::mem::take(&mut self.done))
    }
}

impl Drop for PartialFolder {
    fn drop(&mut self) {
        if self.renamed {
            return;
        }
        match fs::remove_dir_all(&self.partial) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                tracing::warn!("results: {} stayed: {error}", self.partial.display());
            }
            _ => {}
        }
    }
}

fn synced(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        match entry.file_type()?.is_dir() {
            true => synced(&entry.path())?,
            false => File::open(entry.path())?.sync_all()?,
        }
    }
    File::open(folder)?.sync_all()
}

fn refuse_finished(done: &Path) -> io::Result<()> {
    if done.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} is already complete", done.display()),
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/folder.rs"]
mod tests;
