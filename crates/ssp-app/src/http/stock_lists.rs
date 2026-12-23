use crate::db::source_days::fold_equity;
use sqlx::PgPool;
use ssp_core::candles::calendar::equity_days;
use ssp_core::candles::equity::EquityLists;
use ssp_core::exchange::{Exchange, UnderlyingKind, exchange_of};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard};
use time::OffsetDateTime;

#[derive(Debug, Default)]
pub struct StockLists {
    lists: RwLock<EquityLists>,
    read_from: Mutex<Option<OffsetDateTime>>,
    filling: AtomicBool,
}

pub fn stock_exchange() -> Option<Exchange> {
    exchange_of(UnderlyingKind::Stock, "")
}

impl StockLists {
    pub fn read(&self) -> RwLockReadGuard<'_, EquityLists> {
        self.lists.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn fill(self: &Arc<Self>, pool: Option<PgPool>) {
        let Some(pool) = pool else {
            return;
        };
        if self.filling.swap(true, Ordering::SeqCst) {
            return;
        }
        let lists = Arc::clone(self);
        tokio::spawn(async move {
            lists.read_records(&pool).await;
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

    async fn read_records(&self, pool: &PgPool) {
        let from = *self
            .read_from
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut newest = None;
        let folded = fold_equity(pool, from, |(date, listed, scanned_at)| {
            newest = newest.max(Some(scanned_at));
            self.lists
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .record(date, listed);
        })
        .await;
        if let Err(error) = folded {
            tracing::warn!("the EQUITY scan records were not read: {error}");
            return;
        }
        if let Some(newest) = newest {
            *self
                .read_from
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(newest);
        }
    }
}
