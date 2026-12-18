use serde_json::{Value, json};
use std::path::Path;

pub const CGROUP_ROOT: &str = "/sys/fs/cgroup";
pub const CGROUP_V1: &str = "cgroup_v1";
pub const NO_CGROUP: &str = "no_cgroup";
pub const NO_CONTAINER_CGROUP: &str = "no_container_cgroup";
pub const NO_MEMORY_PEAK: &str = "no_memory_peak";
pub const UNREADABLE: &str = "unreadable";
pub const JEMALLOC_UNREAD: &str = "jemalloc_unread";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figure {
    Bytes(u64),
    Unknown(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allocator {
    System,
    Jemalloc { allocated: Figure, resident: Figure },
    Mimalloc,
}

pub fn cgroup_figures(root: &Path) -> (Figure, Figure) {
    if !root.join("cgroup.controllers").is_file() {
        let why = match root.join("memory").is_dir() {
            true => CGROUP_V1,
            false => NO_CGROUP,
        };
        return (Figure::Unknown(why), Figure::Unknown(why));
    }
    let current = root.join("memory.current");
    if !current.exists() {
        let outside = Figure::Unknown(NO_CONTAINER_CGROUP);
        return (outside, outside);
    }
    let peak = root.join("memory.peak");
    let peak = match peak.exists() {
        true => bytes_in(&peak),
        false => Figure::Unknown(NO_MEMORY_PEAK),
    };
    (bytes_in(&current), peak)
}

fn bytes_in(path: &Path) -> Figure {
    let read = std::fs::read_to_string(path).ok();
    let bytes = read.and_then(|text| text.trim().parse().ok());
    bytes.map_or(Figure::Unknown(UNREADABLE), Figure::Bytes)
}

#[cfg(feature = "jemalloc")]
pub fn allocator_figures() -> Allocator {
    use tikv_jemalloc_ctl::{epoch, stats};
    let unread = Figure::Unknown(JEMALLOC_UNREAD);
    if epoch::advance().is_err() {
        return Allocator::Jemalloc {
            allocated: unread,
            resident: unread,
        };
    }
    let figure = |read: Result<usize, tikv_jemalloc_ctl::Error>| {
        read.map_or(unread, |bytes| Figure::Bytes(bytes as u64))
    };
    Allocator::Jemalloc {
        allocated: figure(stats::allocated::read()),
        resident: figure(stats::resident::read()),
    }
}

#[cfg(feature = "mimalloc")]
pub fn allocator_figures() -> Allocator {
    Allocator::Mimalloc
}

#[cfg(not(any(feature = "jemalloc", feature = "mimalloc")))]
pub fn allocator_figures() -> Allocator {
    Allocator::System
}

fn split(figure: Figure) -> (Option<u64>, Option<&'static str>) {
    match figure {
        Figure::Bytes(bytes) => (Some(bytes), None),
        Figure::Unknown(why) => (None, Some(why)),
    }
}

pub fn memory_view(root: &Path) -> Value {
    let (current, peak) = cgroup_figures(root);
    let ((current_bytes, current_unknown), (peak_bytes, peak_unknown)) =
        (split(current), split(peak));
    let (name, allocated, resident) = match allocator_figures() {
        Allocator::System => ("system", None, None),
        Allocator::Mimalloc => ("mimalloc", None, None),
        Allocator::Jemalloc {
            allocated,
            resident,
        } => ("jemalloc", Some(split(allocated)), Some(split(resident))),
    };
    let allocator_unknown = allocated
        .and_then(|(_, why)| why)
        .or(resident.and_then(|(_, why)| why));
    json!({
        "current_bytes": current_bytes,
        "current_unknown": current_unknown,
        "peak_bytes": peak_bytes,
        "peak_unknown": peak_unknown,
        "allocator": name,
        "allocated_bytes": allocated.and_then(|(bytes, _)| bytes),
        "resident_bytes": resident.and_then(|(bytes, _)| bytes),
        "allocator_unknown": allocator_unknown,
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/memory.rs"]
mod tests;
