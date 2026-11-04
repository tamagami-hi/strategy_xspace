use std::path::{Path, PathBuf};
use uuid::Uuid;

pub fn sweep_folder(data: &Path, owner: Uuid, sweep: Uuid) -> PathBuf {
    let user = data.join("users").join(owner.to_string());
    user.join("sweeps").join(sweep.to_string())
}
