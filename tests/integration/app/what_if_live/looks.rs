use std::fmt::Display;
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_secs(180);
const FIRST: Duration = Duration::from_millis(100);

pub struct Looks {
    began: Instant,
    pause: Duration,
}

impl Looks {
    pub fn begun() -> Self {
        Self {
            began: Instant::now(),
            pause: FIRST,
        }
    }

    pub async fn wait(&mut self, found: impl Display) {
        assert!(self.began.elapsed() < LONG, "{found}");
        tokio::time::sleep(self.pause).await;
        self.pause = self.pause * 3 / 2;
    }
}
