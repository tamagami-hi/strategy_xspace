use ssp_core::candles::calendar::equity_days;
use ssp_core::candles::equity::{EquityLists, equity_stocks};
use ssp_core::exchange::{Exchange, UnderlyingKind, exchange_of};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard};

#[derive(Debug, Default)]
pub struct StockLists {
    lists: RwLock<EquityLists>,
    filling: AtomicBool,
}

pub fn stock_exchange() -> Option<Exchange> {
    exchange_of(UnderlyingKind::Stock, "")
}

impl StockLists {
    pub fn read(&self) -> RwLockReadGuard<'_, EquityLists> {
        self.lists
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn fill(self: &Arc<Self>, root: Option<PathBuf>) {
        let Some(root) = root else {
            return;
        };
        if self.filling.swap(true, Ordering::SeqCst) {
            return;
        }
        let lists = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            lists.read_unread(&root);
            lists.filling.store(false, Ordering::SeqCst);
        });
    }

    pub fn unread(&self, root: &Path) -> u64 {
        let Some(exchange) = stock_exchange() else {
            return 0;
        };
        let lists = self.read();
        let days = equity_days(root, exchange).days;
        days.iter().filter(|day| !lists.is_read(day.date)).count() as u64
    }

    fn read_unread(&self, root: &Path) {
        let Some(exchange) = stock_exchange() else {
            return;
        };
        for day in equity_days(root, exchange).days {
            if self.read().is_read(day.date) {
                continue;
            }
            let listed = equity_stocks(root, exchange, day.date);
            let mut lists = self
                .lists
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            lists.record(day.date, listed);
        }
    }
}
