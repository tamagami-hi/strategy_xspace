use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::{Semaphore, SemaphorePermit};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimitSettings {
    pub rate_per_second: f64,
    pub burst: f64,
    pub in_flight: usize,
    pub wait: Duration,
    pub page_bytes: usize,
}

pub const TARGETS: LimitSettings = LimitSettings {
    rate_per_second: 20.0,
    burst: 40.0,
    in_flight: 8,
    wait: Duration::from_secs(10),
    page_bytes: 32 << 20,
};

struct Bucket {
    tokens: f64,
    at: Instant,
}

pub struct Limits {
    settings: LimitSettings,
    buckets: Mutex<HashMap<String, Bucket>>,
    in_flight: Semaphore,
}

impl Limits {
    pub fn new(settings: LimitSettings) -> Self {
        Self {
            settings,
            buckets: Mutex::new(HashMap::new()),
            in_flight: Semaphore::new(settings.in_flight),
        }
    }

    pub fn page_bytes(&self) -> usize {
        self.settings.page_bytes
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

    pub async fn slot(&self) -> Option<SemaphorePermit<'_>> {
        tokio::time::timeout(self.settings.wait, self.in_flight.acquire())
            .await
            .ok()?
            .ok()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/limits.rs"]
mod tests;
