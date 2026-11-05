use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimitSettings {
    pub rate_per_second: f64,
    pub burst: f64,
    pub in_flight: usize,
    pub wait: Duration,
    pub page_bytes: usize,
    pub shared_bytes: usize,
    pub shared_most: usize,
    pub read_limit: Duration,
    pub write_stall: Duration,
}

const MIB: usize = 1 << 20;

pub const TARGETS: LimitSettings = LimitSettings {
    rate_per_second: 20.0,
    burst: 40.0,
    in_flight: 8,
    wait: Duration::from_secs(10),
    page_bytes: 12 << 20,
    shared_bytes: 64 << 20,
    shared_most: 32 << 20,
    read_limit: Duration::from_secs(900),
    write_stall: Duration::from_secs(30),
};

struct Bucket {
    tokens: f64,
    at: Instant,
}

pub struct Limits {
    settings: LimitSettings,
    buckets: Mutex<HashMap<String, Bucket>>,
    in_flight: Arc<Semaphore>,
    shared: Arc<Semaphore>,
    large: Arc<Semaphore>,
}

pub struct Hold {
    lane: Option<OwnedSemaphorePermit>,
    _slot: OwnedSemaphorePermit,
}

impl Hold {
    pub fn sending(mut self, bytes: usize) -> Option<OwnedSemaphorePermit> {
        let kept = self.lane.as_mut()?.split(bytes.div_ceil(MIB).max(1));
        kept.or(self.lane)
    }
}

impl Limits {
    pub fn new(settings: LimitSettings) -> Self {
        Self {
            settings,
            buckets: Mutex::new(HashMap::new()),
            in_flight: Arc::new(Semaphore::new(settings.in_flight)),
            shared: Arc::new(Semaphore::new(settings.shared_bytes / MIB)),
            large: Arc::new(Semaphore::new(1)),
        }
    }

    pub fn page_bytes(&self) -> usize {
        self.settings.page_bytes
    }

    pub fn read_limit(&self) -> Duration {
        self.settings.read_limit
    }

    pub fn write_stall(&self) -> Duration {
        self.settings.write_stall
    }

    pub fn admit(&self, token: &str, now: Instant) -> bool {
        let mut buckets = self.buckets.lock().unwrap_or_else(PoisonError::into_inner);
        let bucket = buckets.entry(token.to_string()).or_insert(Bucket {
            tokens: self.settings.burst,
            at: now,
        });
        let elapsed = now.saturating_duration_since(bucket.at).as_secs_f64();
        bucket.tokens =
            (bucket.tokens + elapsed * self.settings.rate_per_second).min(self.settings.burst);
        bucket.at = now;
        if bucket.tokens < 1.0 {
            return false;
        }
        bucket.tokens -= 1.0;
        true
    }

    pub async fn hold(&self, bytes: usize) -> Option<Hold> {
        tokio::time::timeout(self.settings.wait, self.taken(bytes))
            .await
            .ok()?
    }

    async fn taken(&self, bytes: usize) -> Option<Hold> {
        let lane = if bytes == 0 {
            None
        } else if bytes > self.settings.shared_most {
            Some(Arc::clone(&self.large).acquire_owned().await.ok()?)
        } else {
            let mib = u32::try_from(bytes.div_ceil(MIB)).ok()?;
            Some(
                Arc::clone(&self.shared)
                    .acquire_many_owned(mib)
                    .await
                    .ok()?,
            )
        };
        let slot = Arc::clone(&self.in_flight).acquire_owned().await.ok()?;
        Some(Hold { lane, _slot: slot })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/limits.rs"]
mod tests;
