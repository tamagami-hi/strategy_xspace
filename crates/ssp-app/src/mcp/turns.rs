use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

pub const EACH: usize = 2;
pub const ALL: usize = 4;
pub const WAIT: Duration = Duration::from_secs(30);

pub struct Turns {
    all: Arc<Semaphore>,
    each: Mutex<HashMap<Uuid, Weak<Semaphore>>>,
    wait: Duration,
}

pub struct Turn {
    _each: OwnedSemaphorePermit,
    _all: OwnedSemaphorePermit,
}

impl Default for Turns {
    fn default() -> Self {
        Self::waiting(WAIT)
    }
}

impl Turns {
    pub fn waiting(wait: Duration) -> Self {
        Self {
            all: Arc::new(Semaphore::new(ALL)),
            each: Mutex::new(HashMap::new()),
            wait,
        }
    }

    fn slots(&self, client: Uuid) -> Arc<Semaphore> {
        let mut each = self
            .each
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        each.retain(|_, slots| slots.strong_count() > 0);
        if let Some(slots) = each.get(&client).and_then(Weak::upgrade) {
            return slots;
        }
        let slots = Arc::new(Semaphore::new(EACH));
        each.insert(client, Arc::downgrade(&slots));
        slots
    }

    pub async fn take(&self, client: Uuid) -> Option<Turn> {
        let slots = self.slots(client);
        let all = self.all.clone();
        tokio::time::timeout(self.wait, async move {
            let each = slots.acquire_owned().await.ok()?;
            let all = all.acquire_owned().await.ok()?;
            Some(Turn {
                _each: each,
                _all: all,
            })
        })
        .await
        .ok()
        .flatten()
    }

    pub fn wait_seconds(&self) -> u64 {
        self.wait.as_secs().max(1)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/turns.rs"]
mod tests;
