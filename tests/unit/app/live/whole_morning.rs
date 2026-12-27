use super::tests::running::{STRIKES, grow, write as write_raw};
use super::tests::*;
use super::*;
use crate::live::desk::Live;
use crate::live::desk::Reader;
use crate::live::hours::tests::{MONDAY, monday};
use crate::live::lists::tests::{bfo, leg_token, nfo, nse, write as write_lists};
use crate::live::morning::tests::served::{TokenService, grant};
use crate::live::morning::tests::ticker::{LONGEST_WAIT, Ticker};
use crate::live::morning::tests::ticks::{index, leg, message};
use crate::live::settings::LiveSetup;
use crate::live::settings::tests::made_up;
use serde_json::{Value, json};
use ssp_core::live::day::RunningDay;
use ssp_core::live::minute::{Minute, Source};
use std::time::{Duration as Wait, Instant};
use tokio_tungstenite::tungstenite::Message;

const TOKENS: [&str; 2] = ["the-first-made-up-token", "the-second-made-up-token"];

struct World {
    hand: Hand,
    live: Arc<Live>,
    calendar: Calendar,
    tokens: TokenService,
    ticker: Ticker,
    root: tempfile::TempDir,
    lists: tempfile::TempDir,
}

#[derive(Clone, Copy)]
enum Says {
    Prices,
    OldIndex,
    Beats,
    Gone,
}

fn ticks_before(row: i64, index_lags: u32) -> Message {
    let last = (2_455_000 + row) as u32;
    let now = (after(row - 1).unix_timestamp()) as u32;
    let of = now - index_lags;
    let mut packets = vec![
        index(256_265, last, 2_440_000, of),
        index(264_969, 1_250, 1_240, of),
    ];
    for (at, strike) in STRIKES.into_iter().enumerate() {
        let (last, volume) = ((10_000 + at as i64 + row) as u32, (75 * (row + 1)) as u32);
        packets.extend([0, 1].map(|side| leg(leg_token(strike, side), last, volume, now)));
    }
    Message::binary(message(&packets))
}

impl World {
    async fn new() -> Self {
        let tokens = TokenService::answering(TOKENS.map(grant)).await;
        let ticker = Ticker::start().await;
        let root = tempfile::tempdir().unwrap();
        let lists = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("INDICES")).unwrap();
        let mut world = Self {
            hand: Hand::new(),
            live: live(None),
            calendar: calendar(),
            tokens,
            ticker,
            root,
            lists,
        };
        world.starts();
        world
    }

    fn starts(&mut self) {
        let mut settings = made_up(&self.tokens.url());
        settings.ticker_url = self.ticker.url();
        settings.lists_url = "http://127.0.0.1:9/instruments".to_string();
        settings.instruments = self.lists.path().to_path_buf();
        let setup = LiveSetup::On(Box::new(settings));
        self.live = Arc::new(Live::of(&setup, Some(self.root.path().to_path_buf())));
        self.hand = Hand::new();
    }

    async fn at(&mut self, now: OffsetDateTime) -> Value {
        self.hand.step(&self.live, &self.calendar, now).await;
        self.live.view(Reader::Admin, now)
    }

    async fn until(
        &mut self,
        now: OffsetDateTime,
        what: &str,
        is_so: impl Fn(&Self, &Value) -> bool,
    ) {
        let until = Instant::now() + LONGEST_WAIT;
        loop {
            let view = self.at(now).await;
            if is_so(self, &view) {
                return;
            }
            assert!(Instant::now() < until, "never {what}: {view}");
            tokio::time::sleep(Wait::from_millis(1)).await;
        }
    }

    async fn second(&mut self, second: i64, says: Says) {
        let now = after(second);
        *self.hand.clock.0.lock().unwrap() = now;
        let rows = second as u64..second as u64 + 1;
        let open = unix(monday().open);
        grow(self.root.path(), NAMES, (open, rows), unix(now));
        match says {
            Says::Prices => {
                self.ticker.tell(ticks_before(second + 1, 0)).await;
                assert_eq!(self.live.line(), Line::Delivers { last: now });
            }
            Says::OldIndex => self.ticker.tell(ticks_before(second + 1, 11)).await,
            Says::Beats => self.ticker.tell(Message::binary(vec![0])).await,
            Says::Gone => {}
        }
        self.at(now).await;
    }

    fn day(&self) -> Arc<RunningDay> {
        self.live.day(nifty()).unwrap()
    }

    fn sources(&self) -> Vec<Source> {
        self.day().minutes().map(|minute| minute.source).collect()
    }
}

#[derive(Debug, PartialEq)]
struct Told {
    ends: u64,
    indices: [Option<i64>; 3],
    sides: [Vec<Option<i64>>; 2],
}

fn told(minute: &Minute) -> Told {
    Told {
        ends: minute.ends,
        indices: [minute.opened, minute.index, minute.vix],
        sides: [minute.calls.clone(), minute.puts.clone()],
    }
}

fn assert_as_the_file_alone(day: &RunningDay, minutes: u64) {
    let root = tempfile::tempdir().unwrap();
    let open = unix(monday().open);
    let seconds = minutes * 60 + 1;
    write_raw(root.path(), NAMES, (open, seconds), open + seconds);
    let asked = Asked {
        underlying: nifty(),
        date: MONDAY,
        open,
        close: unix(monday().close),
    };
    let mut alone = Followed::of(Some(root.path().to_path_buf()), asked);
    alone.take_in(open + seconds, false).unwrap();
    let all = |day: &RunningDay| day.minutes().map(|minute| told(minute)).collect::<Vec<_>>();
    assert_eq!(all(day), all(alone.day().unwrap()));
    assert_eq!(day.minutes().count() as u64, minutes);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_whole_morning_with_a_drop_and_a_restart_gives_the_day_whole() {
    use Source::{Line as L, Recorder as R};
    let mut world = World::new().await;
    let token_from = monday().token_from();
    let view = world.at(token_from - Duration::hours(3)).await;
    assert_eq!(
        (&view["state"], &view["waiting_for"]),
        (&json!("waiting"), &json!("token"))
    );
    assert_eq!(view["expected_ts"], unix(token_from) * 1_000);
    world.at(token_from - Duration::seconds(1)).await;
    assert!(world.tokens.asked().is_empty());
    world
        .until(token_from, "waiting for the list", |_, view| {
            view["waiting_for"] == "list"
        })
        .await;
    assert_eq!(world.tokens.asked().len(), 1);

    let listed = [("NSE", nse()), ("NFO", nfo(&STRIKES)), ("BFO", bfo())];
    write_lists(world.lists.path(), MONDAY, &listed);
    let line_from = monday().line_from();
    world
        .until(line_from, "subscribed", |world, _| {
            world.ticker.asked().len() == 2
        })
        .await;
    world.at(after(-1)).await;
    world.ticker.tell(ticks_before(0, 0)).await;
    world
        .until(after(-1), "waiting for the open", |_, view| {
            view["waiting_for"] == "open"
        })
        .await;

    for second in 0..100 {
        world.second(second, Says::Prices).await;
    }
    let view = world.live.view(Reader::Admin, after(99));
    assert_eq!(
        (&view["state"], &view["reason"]),
        (&json!("live"), &Value::Null)
    );
    assert_eq!(
        view["last_price"],
        json!({"ts": unix(after(99)) * 1_000, "from": "line"})
    );
    assert_eq!(view["underlyings"], json!([]));

    world.live.turn_on(nifty()).unwrap();
    for second in 100..250 {
        world.second(second, Says::Prices).await;
    }
    world.ticker.drop_the_lines();
    world
        .until(after(249), "from the file", |_, view| {
            view["last_price"]["from"] == "file"
        })
        .await;
    assert_eq!(
        world.live.view(Reader::Admin, after(249))["reason"],
        "line_lost"
    );
    for second in 250..257 {
        world.second(second, Says::Gone).await;
    }
    world
        .until(after(257), "opened again", |world, _| {
            world.ticker.heads().len() == 2
        })
        .await;
    for second in 257..270 {
        world.second(second, Says::Beats).await;
    }
    for second in 270..400 {
        world.second(second, Says::Prices).await;
    }
    assert_eq!(world.sources(), [R, R, L, L, R, L]);
    assert_as_the_file_alone(&world.day(), 6);

    world.starts();
    world
        .until(after(400), "subscribed anew", |world, _| {
            world.ticker.heads().len() == 3
        })
        .await;
    assert_eq!(world.tokens.asked().len(), 2);
    assert!(world.live.day(nifty()).is_none());
    for second in 400..420 {
        world.second(second, Says::Prices).await;
    }
    world.live.turn_on(nifty()).unwrap();
    for second in 420..=606 {
        world.second(second, Says::Prices).await;
    }
    assert_eq!(world.sources(), [R, R, R, R, R, R, R, R, L, L]);
    assert_as_the_file_alone(&world.day(), 10);
    let newest = world.live.newest(nifty()).unwrap();
    assert_eq!(newest.second, unix(after(606)));
    assert_eq!(newest.closes.index, Some(24_556.06));
    let view = world.live.view(Reader::Admin, after(606));
    assert_eq!(view["underlyings"][0]["missing_minutes"], json!([]));
    assert_eq!(view["warnings"], json!([]));

    let view = world.at(monday().close).await;
    assert_eq!(view["state"], "closed");
    assert!(TOKENS.iter().all(|token| !view.to_string().contains(token)));
    let heads = world.ticker.heads();
    assert!(heads[0].contains(TOKENS[0]) && heads[2].contains(TOKENS[1]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_index_that_is_always_late_costs_no_minute_and_no_second_and_is_named() {
    let mut world = World::new().await;
    let listed = [("NSE", nse()), ("NFO", nfo(&STRIKES)), ("BFO", bfo())];
    write_lists(world.lists.path(), MONDAY, &listed);
    world
        .until(after(-60), "subscribed", |world, _| {
            world.ticker.asked().len() == 2
        })
        .await;
    for second in 0..=125 {
        if second == 5 {
            world.live.turn_on(nifty()).unwrap();
        }
        world.second(second, Says::OldIndex).await;
        if second >= 60 {
            let minutes = world.day().minutes().count() as i64;
            assert_eq!(minutes, second / 60, "at {second}");
        }
    }
    assert!(world.ticker.asked().len() > 2);
    assert_eq!(world.sources(), [Source::Recorder; 2]);
    let newest = world.live.newest(nifty()).unwrap();
    assert_eq!(newest.second, unix(after(125)));
    assert_eq!(newest.closes.index, Some(24_551.25));
    let view = world.live.view(Reader::Others, after(125));
    let said = (&view["state"], &view["reason"], &view["last_price"]["from"]);
    assert_eq!(said, (&json!("live"), &json!("line_late"), &json!("file")));
    assert_eq!(world.ticker.heads().len(), 1);
}
