use std::fs;

const STATUS: &str = "/proc/self/status";

pub fn peak_rss_kib() -> Option<u64> {
    vm_hwm_kib(&fs::read_to_string(STATUS).ok()?)
}

pub fn vm_hwm_kib(status: &str) -> Option<u64> {
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?;
    let mut words = line.split_whitespace();
    let kib = words.next()?.parse().ok()?;
    (words.next() == Some("kB") && words.next().is_none()).then_some(kib)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/peak.rs"]
mod tests;
