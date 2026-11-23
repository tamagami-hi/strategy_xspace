use crate::margin::store::{Store, days, held, read_days};
use crate::margin::support::{ATM, LOT, MONTHLY};
use crate::results::trades::Trade;
use crate::span::support::{DAY, call};
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use time::Date;
use time::macros::{date, time};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

const SECOND: Date = date!(2026 - 11 - 05);
const MARGIN: i64 = 15_600_000 + 3_120_000;

struct Warned(Arc<AtomicUsize>);

impl Subscriber for Warned {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let own = event.metadata().target().starts_with("ssp_core::margin");
        if own && *event.metadata().level() == Level::WARN {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

fn warnings(read: impl FnOnce()) -> usize {
    let count = Arc::new(AtomicUsize::new(0));
    tracing::subscriber::with_default(Warned(count.clone()), read);
    count.load(Ordering::Relaxed)
}

fn short(id: u32, date: Date) -> Trade {
    let exit = Some((date, time!(10:00), 30_000));
    let entry = (date, time!(09:20), 30_000);
    held(id, call(MONTHLY, ATM), -LOT, entry, exit)
}

#[test]
fn tables_that_cannot_be_kept_leave_the_margins_known_and_are_said_once() {
    let store = Store::new();
    store.whole_day(DAY);
    store.whole_day(SECOND);
    let trades = [short(1, DAY), short(2, SECOND)];
    let dates = days(&[DAY, SECOND]);
    let kept = warnings(|| drop(read_days(&store, &trades, &dates)));
    assert_eq!(kept, 0);
    let tables = store.tables();
    fs::remove_dir_all(&tables).unwrap();
    fs::write(&tables, "").unwrap();
    for _ in 0..2 {
        let said = warnings(|| {
            let read = read_days(&store, &trades, &dates);
            let margins: Vec<Option<i64>> = read.iter().map(|day| day.m_t).collect();
            assert_eq!(margins, [Some(MARGIN); 2]);
        });
        assert_eq!(said, 1);
    }
}
