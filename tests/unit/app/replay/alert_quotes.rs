use super::*;
use ssp_core::archive::chain::columns::Column;
use ssp_core::archive::chain::columns::PriceField;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use std::path::Path;
use time::macros::date;

fn quotes() -> Quotes {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let bid = [Column::Price(PriceField::Bid)];
    Some(Arc::new(
        DayColumns::open(&root, nifty, date!(2026 - 10 - 29), &bid).unwrap(),
    ))
}

fn answering(kept: bool, answer: Result<Value, Refusal>) -> Handle {
    let (commands, received) = mpsc::channel();
    let (_, state) = watch::channel(Value::Null);
    let (events, _) = broadcast::channel(1);
    std::thread::spawn(move || {
        if let Ok(Command::Alerts(_, _, reply)) = received.recv() {
            let _ = reply.send((answer, kept));
        }
    });
    Handle {
        id: Uuid::now_v7(),
        owner: Uuid::now_v7(),
        watched: Watched::Index(Underlying::from_name("NIFTY").unwrap()),
        first_second: 0,
        day: HeldDay::Chain(Weak::new()),
        commands,
        state,
        events,
        levels: SharedLevels::default(),
        history: SharedHistory::default(),
        quotes_kept: AtomicBool::new(false),
        what_if: Arc::default(),
    }
}

#[tokio::test]
async fn quotes_refused_before_the_session_stores_them_are_not_kept() {
    let handle = answering(false, Err(Refusal::StrategyAttached));
    let answer = handle.alerts(AlertAsked::List, quotes()).await.unwrap();
    assert!(answer.is_err());
    assert!(!handle.quotes_kept());
}

#[tokio::test]
async fn quotes_are_kept_once_the_session_says_it_holds_them() {
    let handle = answering(true, Ok(Value::Null));
    handle
        .alerts(AlertAsked::List, None)
        .await
        .unwrap()
        .unwrap();
    assert!(handle.quotes_kept());
}
