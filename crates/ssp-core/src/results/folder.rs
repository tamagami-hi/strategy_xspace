use std::fs;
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

    pub fn path(&self) -> &Path {
        &self.partial
    }

    pub fn finish(self) -> io::Result<PathBuf> {
        refuse_finished(&self.done)?;
        fs::rename(&self.partial, &self.done)?;
        Ok(self.done)
    }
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
