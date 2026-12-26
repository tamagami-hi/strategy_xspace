use super::*;
use crate::replay::history::SharedHistory;
use ssp_core::archive::layout::Underlying;
use std::sync::Barrier;

const CALLERS: usize = 8;
const ROUNDS: usize = 300;

fn handle_of(owner: Uuid) -> Arc<Handle> {
    let (commands, _) = mpsc::channel();
    let (_, state) = watch::channel(Value::Null);
    let (events, _) = broadcast::channel(1);
    Arc::new(Handle {
        id: Uuid::now_v7(),
        owner,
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
    })
}

fn raced(owners: &[Uuid], most: usize) -> usize {
    let replays = Replays::default();
    let gate = Barrier::new(owners.len());
    let (open, gate) = (&replays, &gate);
    std::thread::scope(|scope| {
        for owner in owners {
            scope.spawn(move || {
                let handle = handle_of(*owner);
                gate.wait();
                let _ = open.admitted(&handle, most);
            });
        }
    });
    replays.held().len()
}

#[test]
fn opens_racing_for_one_user_leave_one_session_held() {
    let owners = [Uuid::now_v7(); CALLERS];
    for round in 0..ROUNDS {
        assert_eq!(raced(&owners, 1), 1, "round {round}");
    }
}

#[test]
fn opens_racing_for_every_user_stay_within_the_replays_set_aside() {
    let owners: Vec<Uuid> = (0..CALLERS).map(|_| Uuid::now_v7()).collect();
    for round in 0..ROUNDS {
        assert_eq!(raced(&owners, 1), MOST_REPLAYS, "round {round}");
    }
}
