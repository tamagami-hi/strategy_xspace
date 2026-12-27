use ssp_app::clock::Clock;
use ssp_app::config::Secret;
use ssp_app::live::desk::Live;
use ssp_app::live::hours::Hours;
use ssp_app::live::morning::Morning;
use ssp_app::live::settings::{LiveSettings, LiveSetup};
use ssp_app::live::standing::Line;
use ssp_app::logs;
use ssp_core::archive::layout::Underlying;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ticker::{LONGEST_WAIT, Ticker};
use ticks::{index, leg, message};
use time::OffsetDateTime;
use time::macros::datetime;
use token::{TokenService, grant};
use tokio_tungstenite::tungstenite::Message;

#[path = "../support/live_line.rs"]
mod ticker;
#[path = "../support/live_ticks.rs"]
mod ticks;
#[path = "../support/live_token.rs"]
mod token;

const OPEN: OffsetDateTime = datetime!(2026-12-28 09:15 +05:30);
const TOKEN: &str = "tokenthatnobodymaysee";
const KEY: &str = "keythatnobodymaysee";
const ACCESS_ID: &str = "idthatnobodymaysee";
const ACCESS_WORD: &str = "wordthatnobodymaysee";
const SEED: &str = "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP";
const USER: &str = "MU0001";

struct Stands;

impl Clock for Stands {
    fn now(&self) -> OffsetDateTime {
        OPEN
    }
}

#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn settings(tokens: &TokenService, ticker: &Ticker, folder: &Path) -> LiveSettings {
    let folder = folder.display().to_string();
    let setup = LiveSetup::from_lookup(|name| {
        let value = match name {
            "SSP_LIVE_TOKEN_URL" => "https://made-up.beonedge.in/api/v1/token",
            "SSP_LIVE_TOKEN_CF_CLIENT_ID" => ACCESS_ID,
            "SSP_LIVE_TOKEN_CF_CLIENT_SECRET" => ACCESS_WORD,
            "SSP_LIVE_TOKEN_TOTP_SEED" => SEED,
            "SSP_LIVE_KITE_API_KEY" => KEY,
            "SSP_LIVE_KITE_USER_ID" => USER,
            "SSP_INSTRUMENTS_DIR" => folder.as_str(),
            other => panic!("{other} is no setting of the live prices"),
        };
        Some(value.to_string())
    });
    let LiveSetup::On(settings) = setup else {
        panic!("{setup:?}");
    };
    LiveSettings {
        token_url: Secret(tokens.url()),
        ticker_url: ticker.url(),
        lists_url: "http://127.0.0.1:9/instruments".to_string(),
        ..*settings
    }
}

fn write_the_lists(folder: &Path) {
    let day = folder.join("2026-12-28");
    std::fs::create_dir_all(&day).unwrap();
    let header = "instrument_token,exchange_token,tradingsymbol,name,last_price,expiry,strike,\
                  tick_size,lot_size,instrument_type,segment,exchange";
    let nifty = "256265,1,NIFTY 50,NIFTY 50,0,,0,0,0,EQ,INDICES,NSE";
    for (list, row) in [("NSE", nifty), ("NFO", ""), ("BFO", "")] {
        std::fs::write(
            day.join(format!("{list}.csv")),
            format!("{header}\n{row}\n"),
        )
        .unwrap();
    }
}

async fn until(what: &str, is_so: impl Fn() -> bool) {
    let until = Instant::now() + LONGEST_WAIT;
    while !is_so() {
        assert!(Instant::now() < until, "never {what}");
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

#[tokio::test]
async fn a_full_trace_of_a_morning_names_no_secret_and_nothing_of_the_lines_library() {
    let written = Written::default();
    let writer = written.clone();
    tracing_subscriber::fmt()
        .with_env_filter(logs::filter(Some("trace")))
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .init();
    let folder = tempfile::tempdir().unwrap();
    write_the_lists(folder.path());
    let tokens = TokenService::answering([grant(TOKEN)]).await;
    let ticker = Ticker::start().await;
    let live = Arc::new(Live::of(&LiveSetup::from_lookup(|_| None), None));
    let settings = settings(&tokens, &ticker, folder.path());
    let hours = Hours {
        date: OPEN.date(),
        open: OPEN,
        close: OPEN + time::Duration::hours(6),
    };
    let code = settings.seed.code_at(OPEN);
    let morning = Morning {
        live: live.clone(),
        settings,
        clock: Arc::new(Stands),
        hours,
        each: [(Underlying::from_name("NIFTY").unwrap(), hours)].into(),
        pause: Duration::from_millis(5),
    };
    tokio::spawn(morning.run());
    until("subscribed", || ticker.asked().len() == 2).await;
    tracing::trace!("a line of this test at the finest level");
    let at = OPEN.unix_timestamp() as u32;
    let packets = [
        index(256_265, 2_451_000, 2_440_000, at),
        leg(2, 9_000, 75, at),
    ];
    ticker.tell(Message::binary(message(&packets))).await;
    until("a price", || live.line() == Line::Delivers { last: OPEN }).await;
    ticker.refuse(Some(403));
    ticker.drop_the_lines();
    until("a loss", || matches!(live.line(), Line::Waiting { .. })).await;
    let head = ticker.heads().remove(0);
    assert!(head.contains(TOKEN) && head.contains(KEY), "{head}");
    assert_eq!(tokens.asked()[0].body["totp"], code);
    let written = String::from_utf8(written.0.lock().unwrap().clone()).unwrap();
    assert!(written.contains("at the finest level"), "{written}");
    assert!(written.contains("live: the line was closed"), "{written}");
    for secret in [
        TOKEN,
        KEY,
        ACCESS_ID,
        ACCESS_WORD,
        SEED,
        USER,
        code.as_str(),
    ] {
        assert!(!written.contains(secret), "{secret}: {written}");
    }
    for library in [
        "tungstenite",
        "hyper",
        "TRACE reqwest",
        "DEBUG reqwest",
        "DEBUG rustls",
    ] {
        assert!(!written.contains(library), "{library}: {written}");
    }
}
