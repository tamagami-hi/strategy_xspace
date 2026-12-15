use crate::db::settings::{BUILDER_MEMORY, JOB_ROOM};
use crate::jobs::kind::Kind;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;
use std::fmt;
use std::path::PathBuf;

pub const CGROUP: &str = "/sys/fs/cgroup";
pub const MEMINFO: &str = "/proc/meminfo";
const MIB: u64 = 1_048_576;
const KIB: u64 = 1024;
const HOST_SHARE_KEPT_FREE: u128 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuQuota {
    pub quota: u64,
    pub period: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Readings {
    pub memory_limit: Option<u64>,
    pub memory_used: Option<u64>,
    pub host_available: Option<u64>,
    pub host_total: Option<u64>,
    pub cpu_quota: Option<CpuQuota>,
}

pub trait Gauge: Send + Sync {
    fn read(&self) -> Readings;
}

impl Gauge for Readings {
    fn read(&self) -> Readings {
        *self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    pub cgroup: PathBuf,
    pub meminfo: PathBuf,
}

impl Machine {
    pub fn this_container() -> Self {
        Self {
            cgroup: PathBuf::from(CGROUP),
            meminfo: PathBuf::from(MEMINFO),
        }
    }

    fn cgroup_file(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.cgroup.join(name)).ok()
    }
}

impl Gauge for Machine {
    fn read(&self) -> Readings {
        let host = std::fs::read_to_string(&self.meminfo).ok();
        let current = self.cgroup_file("memory.current");
        let inactive = self.cgroup_file("memory.stat");
        Readings {
            memory_limit: self.cgroup_file("memory.max").as_deref().and_then(whole),
            memory_used: current
                .as_deref()
                .and_then(whole)
                .zip(inactive.as_deref().and_then(inactive_file))
                .and_then(|(current, inactive)| current.checked_sub(inactive)),
            host_available: host
                .as_deref()
                .and_then(|text| meminfo(text, "MemAvailable")),
            host_total: host.as_deref().and_then(|text| meminfo(text, "MemTotal")),
            cpu_quota: self.cgroup_file("cpu.max").as_deref().and_then(cpu_max),
        }
    }
}

pub fn whole(text: &str) -> Option<u64> {
    text.trim().parse().ok()
}

pub fn inactive_file(stat: &str) -> Option<u64> {
    stat.lines()
        .find_map(|line| line.strip_prefix("inactive_file "))
        .and_then(whole)
}

pub fn meminfo(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if words.next()?.strip_suffix(':')? != key {
            return None;
        }
        let amount: u64 = words.next()?.parse().ok()?;
        if words.next()? != "kB" {
            return None;
        }
        amount.checked_mul(KIB)
    })
}

pub fn cpu_max(text: &str) -> Option<CpuQuota> {
    let mut words = text.split_whitespace();
    let quota = words.next()?.parse().ok()?;
    let period = words.next()?.parse().ok().filter(|period| *period > 0)?;
    Some(CpuQuota { quota, period })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    NoBudget,
    Unread,
    Cores,
    Container,
    HostFloor,
}

impl fmt::Display for Held {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoBudget => "no builder job budget is set",
            Self::Unread => "a memory or CPU figure is unread or unlimited",
            Self::Cores => "builder jobs fill the container's cores",
            Self::Container => "the container's free memory is short of the budgets",
            Self::HostFloor => "the box would keep less than a fifth of its memory free",
        })
    }
}

pub fn budget_of(value: Option<&Value>) -> Option<u64> {
    value?
        .as_u64()
        .filter(|mib| *mib > 0)
        .and_then(|mib| mib.checked_mul(MIB))
}

pub fn room_for(readings: &Readings, budget: u64, busy: u64) -> Result<(), Held> {
    let (Some(limit), Some(used), Some(available), Some(total), Some(cpu)) = (
        readings.memory_limit,
        readings.memory_used,
        readings.host_available,
        readings.host_total,
        readings.cpu_quota,
    ) else {
        return Err(Held::Unread);
    };
    if u128::from(busy) * u128::from(cpu.period) >= u128::from(cpu.quota) {
        return Err(Held::Cores);
    }
    let reserved = u128::from(budget) * (u128::from(busy) + 1);
    if u128::from(used) + reserved > u128::from(limit) {
        return Err(Held::Container);
    }
    let kept = HOST_SHARE_KEPT_FREE * u128::from(available);
    if kept < HOST_SHARE_KEPT_FREE * reserved + u128::from(total) {
        return Err(Held::HostFloor);
    }
    Ok(())
}

pub async fn decide(
    connection: &mut PgConnection,
    gauge: &dyn Gauge,
) -> sqlx::Result<Option<bool>> {
    let builders: Vec<&str> = Kind::BUILDERS.iter().map(|kind| kind.name()).collect();
    let (by_room, budget, busy): (Option<Json<Value>>, Option<Json<Value>>, i64) = sqlx::query_as(
        "select (select value from settings where key = $1), \
             (select value from settings where key = $2), \
             (select count(*) from jobs where status in ('claimed', 'running') \
              and kind = any($3))",
    )
    .bind(JOB_ROOM)
    .bind(BUILDER_MEMORY)
    .bind(&builders)
    .fetch_one(connection)
    .await?;
    if by_room.map(|value| value.0) != Some(Value::Bool(true)) {
        return Ok(None);
    }
    let room = budget_of(budget.as_ref().map(|value| &value.0))
        .ok_or(Held::NoBudget)
        .and_then(|budget| room_for(&gauge.read(), budget, busy.unsigned_abs()));
    if let Err(held) = room {
        tracing::debug!("jobs: no room for a builder job: {held}");
    }
    Ok(Some(room.is_ok()))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/room.rs"]
mod tests;
