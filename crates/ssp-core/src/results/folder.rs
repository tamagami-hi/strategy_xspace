use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct PartialFolder {
    partial: PathBuf,
    done: PathBuf,
}

impl PartialFolder {
    pub fn create(parent: &Path, name: &str) -> io::Result<Self> {
        let done = parent.join(name);
        let partial = parent.join(format!(".{name}.partial"));
        refuse_finished(&done)?;
        fs::create_dir_all(parent)?;
        fs::create_dir(&partial)?;
        Ok(Self { partial, done })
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

    pub fn finish(self) -> io::Result<PathBuf> {
        refuse_finished(&self.done)?;
        synced(&self.partial)?;
        fs::rename(&self.partial, &self.done)?;
        if let Some(parent) = self.done.parent() {
            File::open(parent)?.sync_all()?;
        }
        Ok(self.done)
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
