use super::*;
use crate::live::desk::NotTurnedOn;
use crate::live::desk::Reader;
use crate::live::hours::tests::{MONDAY, monday};
use crate::live::settings::LiveSetup;
use crate::live::standing::State;
use running::write;
use serde_json::{Value, json};
use ssp_core::tables::{DayKind, Segment};
use ssp_core::whatif::played::PlayedDay;
use std::path::PathBuf;
use std::sync::Mutex;
use time::macros::{date, time};

#[path = "../../../integration/support/live_running.rs"]
pub(super) mod running;

pub(super) const NAMES: (&str, &str, &str) = ("2026-12-28", "NIFTY", "2026-12-29");

pub(super) fn calendar() -> Calendar {
    let row = |exchange| SessionRow {
        id: 1,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:45),
        expiring_index_close: None,
        effective_from: date!(2026 - 12 - 07),
        verified: false,
        on_date: None,
    };
    Calendar {
        sessions: Exchange::ALL.map(row).to_vec(),
        holidays: vec![HolidayRow {
            date: date!(2026 - 12 - 25),
            exchange: Exchange::Nse,
            kind: DayKind::Holiday,
        }],
    }
}

pub(super) struct HandClock(pub(super) Mutex<OffsetDateTime>);

impl Clock for HandClock {
    fn now(&self) -> OffsetDateTime {
        *self.0.lock().unwrap()
    }
}

pub(super) struct Hand {
    pub(super) clock: Arc<HandClock>,
    following: Following,
}

impl Hand {
    pub(super) fn new() -> Self {
        let clock = Arc::new(HandClock(Mutex::new(monday().open)));
        let pause = std::time::Duration::from_millis(2);
        Self {
            following: Following::of(clock.clone(), pause),
            clock,
        }
    }

    pub(super) async fn step(
        &mut self,
        live: &Arc<Live>,
        calendar: &Calendar,
        now: OffsetDateTime,
    ) {
        *self.clock.0.lock().unwrap() = now;
        self.following.step(live, calendar).await;
    }
}

pub(super) fn live(running: Option<PathBuf>) -> Arc<Live> {
    Arc::new(Live::of(&LiveSetup::from_lookup(|_| None), running))
}

pub(super) fn after(seconds: i64) -> OffsetDateTime {
    monday().open + Duration::seconds(seconds)
}

fn recorded(root: &Path, seconds: u64) {
    let open = unix(monday().open);
    write(root, NAMES, (open, seconds), open + seconds);
}

pub(super) fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

fn minutes(live: &Live, now: OffsetDateTime) -> Value {
    live.view(Reader::Admin, now)["underlyings"].clone()
}

#[tokio::test]
async fn with_no_setting_at_all_the_recorders_file_carries_the_day_minute_by_minute() {
    let root = tempfile::tempdir().unwrap();
    let live = live(Some(root.path().to_path_buf()));
    let (mut following, calendar) = (Hand::new(), calendar());
    recorded(root.path(), 130);
    following.step(&live, &calendar, after(131)).await;
    let view = live.view(Reader::Admin, after(131));
    assert_eq!(
        (&view["state"], &view["reason"]),
        (&json!("live"), &json!("not_set_up"))
    );
    assert_eq!(view["last_price"]["from"], "file");
    assert_eq!(view["missing_settings"].as_array().unwrap().len(), 7);
    assert_eq!(view["underlyings"], json!([]));
    live.turn_on(nifty()).unwrap();
    following.step(&live, &calendar, after(131)).await;
    let expected = json!([{"underlying": "NIFTY", "expiry": "2026-12-29", "minutes": 2,
        "missing_minutes": [], "refused": null}]);
    assert_eq!(minutes(&live, after(131)), expected);
    recorded(root.path(), 182);
    following.step(&live, &calendar, after(183)).await;
    let day = live.day(nifty()).unwrap();
    assert_eq!(day.newest(), Some(unix(after(180))));
    let (from, quotes) = live.quotes(nifty()).unwrap();
    assert_eq!((from, quotes.second), (From::File, unix(after(181))));
    assert_eq!(quotes.strikes.len(), running::STRIKES.len());
    let index = day.closes(unix(after(180))).index.unwrap();
    assert!((index - 24_551.79).abs() < 1e-6, "{index}");
}

#[tokio::test]
async fn a_minute_that_never_came_is_named_once_its_time_is_up() {
    let root = tempfile::tempdir().unwrap();
    let live = live(Some(root.path().to_path_buf()));
    let (mut following, calendar) = (Hand::new(), calendar());
    recorded(root.path(), 61);
    following.step(&live, &calendar, after(61)).await;
    live.turn_on(nifty()).unwrap();
    following.step(&live, &calendar, after(62)).await;
    let missing = |now| minutes(&live, now)[0]["missing_minutes"].clone();
    assert_eq!(missing(after(159)), json!([]));
    assert_eq!(missing(after(160)), json!([unix(after(120)) * 1_000]));
}

#[tokio::test]
async fn the_last_minute_still_comes_after_the_close_and_live_stays_closed() {
    let root = tempfile::tempdir().unwrap();
    let live = live(Some(root.path().to_path_buf()));
    let (mut following, mut calendar) = (Hand::new(), calendar());
    for row in &mut calendar.sessions {
        row.close = time!(09:17);
    }
    recorded(root.path(), 100);
    following.step(&live, &calendar, after(100)).await;
    live.turn_on(nifty()).unwrap();
    recorded(root.path(), 120);
    for now in [120, 121, 151] {
        following.step(&live, &calendar, after(now)).await;
        assert_eq!(live.standing().state, State::Closed);
    }
    assert_eq!(live.day(nifty()).unwrap().newest(), Some(unix(after(120))));
    let refused = live.turn_on(Underlying::from_name("BANKNIFTY").unwrap());
    assert_eq!(refused, Err(NotTurnedOn::NotOpen(State::Closed)));
}

#[tokio::test]
async fn without_the_folder_and_without_the_settings_nothing_is_tried() {
    let calendar = calendar();
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    for running in [None, Some(gone)] {
        let live = live(running);
        Hand::new().step(&live, &calendar, after(100)).await;
        assert_eq!(live.standing().state, State::Off);
    }
}

#[tokio::test]
async fn the_next_day_starts_without_the_days_before() {
    let root = tempfile::tempdir().unwrap();
    let live = live(Some(root.path().to_path_buf()));
    let (mut following, calendar) = (Hand::new(), calendar());
    recorded(root.path(), 100);
    following.step(&live, &calendar, after(100)).await;
    live.turn_on(nifty()).unwrap();
    following.step(&live, &calendar, after(101)).await;
    assert_eq!(following.following.days.len(), 1);
    let tomorrow = after(100) + Duration::days(1);
    following.step(&live, &calendar, tomorrow).await;
    assert!(following.following.days.is_empty() && live.day(nifty()).is_none());
    assert_eq!(
        live.view(Reader::Admin, tomorrow)["date"],
        MONDAY.next_day().unwrap().to_string()
    );
}

#[tokio::test]
async fn an_expiry_in_a_year_whose_holidays_are_not_known_is_named_once() {
    let root = tempfile::tempdir().unwrap();
    let live = live(Some(root.path().to_path_buf()));
    let (mut following, calendar) = (Hand::new(), calendar());
    let open = unix(monday().open);
    let over_new_year = (NAMES.0, NAMES.1, "2027-01-05");
    write(root.path(), over_new_year, (open, 70), open + 70);
    following.step(&live, &calendar, after(70)).await;
    assert_eq!(live.view(Reader::Admin, after(70))["warnings"], json!([]));
    live.turn_on(nifty()).unwrap();
    for second in [71, 72] {
        following.step(&live, &calendar, after(second)).await;
    }
    let warned = json!([{"name": "no_holidays", "of": "2027"}]);
    assert_eq!(live.view(Reader::Admin, after(72))["warnings"], warned);
}
