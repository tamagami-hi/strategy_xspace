use super::*;
use crate::live::desk::Reader;
use crate::live::hours::Today;
use crate::live::hours::tests::{MONDAY, monday};
use crate::live::lists::tests::{bfo, nfo, nse, write};
use crate::live::settings::LiveSetup;
use crate::live::settings::tests::made_up;
use crate::live::standing::{Line, Standing, State};
use served::{TokenService, grant, refusal};
use std::sync::Mutex;
use ticker::Ticker;
use ticks::{index, message};
use tokio_tungstenite::tungstenite::Message;

#[path = "../../../integration/support/live_token.rs"]
pub(crate) mod served;
#[path = "../../../integration/support/live_line.rs"]
pub(crate) mod ticker;
#[path = "../../../integration/support/live_ticks.rs"]
pub(crate) mod ticks;

pub(crate) struct HandClock(pub Mutex<OffsetDateTime>);

impl Clock for HandClock {
    fn now(&self) -> OffsetDateTime {
        *self.0.lock().unwrap()
    }
}

impl HandClock {
    pub(crate) fn set(&self, now: OffsetDateTime) {
        *self.0.lock().unwrap() = now;
    }
}

struct Made {
    live: Arc<Live>,
    clock: Arc<HandClock>,
    tokens: TokenService,
    ticker: Ticker,
    folder: tempfile::TempDir,
}

impl Made {
    async fn at(now: OffsetDateTime, answers: Vec<(u16, String)>) -> Self {
        let live = Arc::new(Live::of(&LiveSetup::from_lookup(|_| None), None));
        live.begin(Today::Session(monday()));
        let folder = tempfile::tempdir().unwrap();
        let lists = [("NSE", nse()), ("NFO", nfo(&[2_450_000])), ("BFO", bfo())];
        write(folder.path(), MONDAY, &lists);
        Self {
            live,
            clock: Arc::new(HandClock(Mutex::new(now))),
            tokens: TokenService::answering(answers).await,
            ticker: Ticker::start().await,
            folder,
        }
    }

    fn begins(&self) {
        let nifty = Underlying::from_name("NIFTY").unwrap();
        let mut settings = made_up(&self.tokens.url());
        settings.ticker_url = self.ticker.url();
        settings.lists_url = "http://127.0.0.1:9/instruments".to_string();
        settings.instruments = self.folder.path().to_path_buf();
        let morning = Morning {
            live: self.live.clone(),
            settings,
            clock: self.clock.clone(),
            hours: monday(),
            each: [(nifty, monday())].into(),
            pause: Wait::from_millis(2),
        };
        tokio::spawn(morning.run());
    }

    async fn until(&self, what: &str, is_so: impl Fn(&Self) -> bool) {
        for _ in 0..2_000 {
            if is_so(self) {
                return;
            }
            sleep(Wait::from_millis(2)).await;
        }
        panic!("never {what}: {:?}", self.live.line());
    }

    async fn says(&self, expected: Line) {
        let what = format!("{expected:?}");
        self.until(&what, |made| made.live.line() == expected).await;
    }
}

fn price(now: OffsetDateTime) -> Vec<u8> {
    message(&[index(
        256_265,
        2_451_000,
        2_440_000,
        now.unix_timestamp() as u32,
    )])
}

fn granted() -> Vec<(u16, String)> {
    vec![grant("a-made-up-token")]
}

fn after(seconds: i64) -> OffsetDateTime {
    monday().open + Duration::seconds(seconds)
}

#[tokio::test]
async fn the_token_is_asked_for_at_its_second_and_refusals_wait_as_they_should() {
    let from = monday().token_from();
    let answers = vec![
        refusal(503, "no_token_yet"),
        refusal(409, "code_already_used"),
        refusal(423, "locked"),
    ];
    let made = Made::at(from - Duration::seconds(1), answers).await;
    made.begins();
    let waits = |at, reason| Line::Waiting {
        what: For::Token,
        expected: Some(at),
        reason,
    };
    made.says(waits(from, None)).await;
    sleep(Wait::from_millis(30)).await;
    assert!(made.tokens.asked().is_empty());
    made.clock.set(from);
    let again = from + Duration::minutes(1);
    made.says(waits(again, Some("no_token_yet"))).await;
    made.clock.set(again);
    let next = crate::live::code::next_step(again);
    made.says(waits(next, Some("code_already_used"))).await;
    made.clock.set(next);
    made.says(Line::Stopped { reason: "locked" }).await;
    assert_eq!(made.tokens.asked().len(), 3);
    assert!(made.ticker.heads().is_empty());
}

#[tokio::test]
async fn the_line_opens_five_minutes_before_the_open_with_key_token_and_every_index() {
    let line_from = monday().line_from();
    let made = Made::at(line_from - Duration::seconds(1), granted()).await;
    made.begins();
    made.until("asked for a token", |made| !made.tokens.asked().is_empty())
        .await;
    sleep(Wait::from_millis(50)).await;
    assert!(made.ticker.heads().is_empty());
    made.clock.set(line_from);
    made.until("subscribed", |made| made.ticker.asked().len() == 2)
        .await;
    let head = made.ticker.heads().remove(0);
    let first = "GET /?api_key=madeupapikey&access_token=a-made-up-token HTTP/1.1";
    assert!(head.starts_with(first), "{head}");
    assert!(head.to_lowercase().contains("x-kite-version: 3"), "{head}");
    let asked = made.ticker.asked();
    let tokens = [256_265, 264_969];
    assert_eq!(asked[0], serde_json::json!({"a": "subscribe", "v": tokens}));
    assert_eq!(
        asked[1],
        serde_json::json!({"a": "mode", "v": ["full", tokens]})
    );
    made.ticker.say(price(line_from));
    made.says(Line::Delivers { last: line_from }).await;
}

#[tokio::test]
async fn a_refused_token_is_not_fought_and_another_one_opens_the_line() {
    let another = "another-made-up-token";
    let answers = [
        granted(),
        granted(),
        vec![(502, "<html>".to_string()), grant(another)],
    ];
    let made = Made::at(after(10), answers.concat()).await;
    made.ticker.refuse(Some(403));
    made.begins();
    let waits = |at, reason| Line::Waiting {
        what: For::Token,
        expected: Some(at),
        reason: Some(reason),
    };
    let minutes = |count: i64| after(10 + 300 * count);
    made.says(waits(minutes(1), "line_refused")).await;
    assert_eq!(
        (made.tokens.asked().len(), made.ticker.heads().len()),
        (1, 1)
    );
    made.clock.set(minutes(1));
    made.says(waits(minutes(2), "line_refused")).await;
    assert_eq!(
        (made.tokens.asked().len(), made.ticker.heads().len()),
        (2, 1)
    );
    made.clock.set(minutes(2));
    made.says(waits(minutes(3), "unreached")).await;
    made.ticker.refuse(None);
    made.clock.set(minutes(3));
    made.until("open", |made| made.ticker.asked().len() == 2)
        .await;
    assert!(made.ticker.heads()[1].contains(another));
}

#[tokio::test]
async fn at_the_close_a_token_is_no_longer_waited_for() {
    let made = Made::at(after(10), granted()).await;
    made.ticker.refuse(Some(401));
    made.begins();
    made.until("refused", |made| made.ticker.heads().len() == 1)
        .await;
    sleep(Wait::from_millis(30)).await;
    made.clock.set(monday().close);
    sleep(Wait::from_millis(50)).await;
    assert_eq!(made.tokens.asked().len(), 1);
}

#[tokio::test]
async fn what_the_broker_says_of_an_error_is_told_to_the_admin_without_a_secret() {
    let made = Made::at(after(10), granted()).await;
    made.begins();
    made.until("open", |made| made.ticker.asked().len() == 2)
        .await;
    let warnings = |made: &Made, reader| made.live.view(reader, after(10))["warnings"].clone();
    let texts = [
        r#"{"type": "order", "data": {"id": "1"}}"#,
        r#"{"type": "error", "data": "Too many a-made-up-token of\n madeupapikey"}"#,
    ];
    for text in texts {
        made.ticker.send(Message::text(text));
    }
    made.until("told", |made| {
        warnings(made, Reader::Admin) != serde_json::json!([])
    })
    .await;
    let told = serde_json::json!([{"name": "line_error", "of": "Too many … of …"}]);
    assert_eq!(warnings(&made, Reader::Admin), told);
    assert_eq!(warnings(&made, Reader::Others), serde_json::json!([]));
}

#[tokio::test]
async fn options_that_say_nothing_for_half_a_minute_are_a_line_lost() {
    let made = Made::at(after(10), granted()).await;
    made.begins();
    made.until("open", |made| made.ticker.asked().len() == 2)
        .await;
    made.live.stand(Standing {
        state: State::Live,
        ..Standing::UNKNOWN
    });
    made.live
        .turn_on(Underlying::from_name("NIFTY").unwrap())
        .unwrap();
    made.ticker.say(price(after(10)));
    made.until("the options asked for", |made| {
        made.ticker.asked().len() == 4
    })
    .await;
    for second in 11..=40 {
        made.clock.set(after(second));
        made.ticker.say(price(after(second)));
        sleep(Wait::from_millis(15)).await;
    }
    assert_eq!(made.live.line(), Line::Delivers { last: after(10) });
    made.clock.set(after(41));
    made.ticker.say(price(after(41)));
    let lost = Line::Waiting {
        what: For::Line,
        expected: Some(after(49)),
        reason: Some("line_lost"),
    };
    made.says(lost).await;
}

#[tokio::test]
async fn a_line_that_is_cut_or_falls_silent_is_opened_again_after_its_pause() {
    let made = Made::at(after(10), granted()).await;
    made.begins();
    made.until("open", |made| made.ticker.asked().len() == 2)
        .await;
    made.ticker.say(price(after(10)));
    made.says(Line::Delivers { last: after(10) }).await;
    made.ticker.drop_the_lines();
    let lost = |at| Line::Waiting {
        what: For::Line,
        expected: Some(at),
        reason: Some("line_lost"),
    };
    made.says(lost(after(18))).await;
    assert_eq!(made.ticker.heads().len(), 1);
    made.clock.set(after(18));
    made.until("open again", |made| made.ticker.asked().len() == 4)
        .await;
    made.clock.set(after(23));
    sleep(Wait::from_millis(30)).await;
    assert_eq!(made.ticker.heads().len(), 2);
    made.ticker.say(vec![0]);
    sleep(Wait::from_millis(30)).await;
    made.clock.set(after(28));
    sleep(Wait::from_millis(30)).await;
    assert_eq!(made.ticker.heads().len(), 2);
    made.clock.set(after(29));
    made.says(lost(after(45))).await;
}

#[tokio::test]
async fn before_the_open_silence_is_no_loss_and_at_the_close_the_line_ends() {
    let made = Made::at(monday().line_from(), granted()).await;
    made.begins();
    made.until("open", |made| made.ticker.asked().len() == 2)
        .await;
    made.clock.set(after(-1));
    sleep(Wait::from_millis(30)).await;
    assert_eq!(made.ticker.heads().len(), 1);
    made.ticker.say(price(after(-1)));
    made.says(Line::Delivers { last: after(-1) }).await;
    made.clock.set(monday().close);
    sleep(Wait::from_millis(50)).await;
    made.clock.set(monday().close + Duration::minutes(30));
    sleep(Wait::from_millis(50)).await;
    assert_eq!(made.ticker.heads().len(), 1);
}

#[tokio::test]
async fn lists_that_do_not_come_by_a_minute_before_the_open_end_in_no_list() {
    let made = Made::at(after(-61), granted()).await;
    std::fs::remove_dir_all(made.folder.path().join(MONDAY.to_string())).unwrap();
    made.begins();
    let waits = Line::Waiting {
        what: For::List,
        expected: Some(monday().line_from()),
        reason: None,
    };
    made.says(waits).await;
    made.clock.set(after(-60));
    made.says(Line::Stopped { reason: "no_list" }).await;
    let warnings = made.live.view(Reader::Admin, after(-60))["warnings"].clone();
    let missing = ["BFO", "NFO", "NSE"];
    let named = missing.map(|list| serde_json::json!({"name": "list_missing", "of": list}));
    assert_eq!(warnings, serde_json::json!(named));
}

#[tokio::test]
async fn an_encrypted_line_is_tried_without_a_panic() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut settings = made_up("https://token.example.test");
    settings.ticker_url = format!("wss://{}", listener.local_addr().unwrap());
    let hangs_up = tokio::spawn(async move { drop(listener.accept().await) });
    let opened = Wire::open(&settings, &Secret("made-up".to_string())).await;
    assert_eq!(opened.err(), Some(Lost::NotOpened));
    hangs_up.await.unwrap();
}
