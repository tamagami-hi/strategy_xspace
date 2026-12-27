use crate::clock::Clock;
use crate::config::Secret;
use crate::live::desk::{LINE_ERROR, Live};
use crate::live::hours::Hours;
use crate::live::line::{Book, Told};
use crate::live::lists::Read;
use crate::live::reopening::Reopening;
use crate::live::settings::LiveSettings;
use crate::live::standing::{For, LINE_LATE, LINE_LOST, LINE_REFUSED, Line, NO_LIST};
use crate::live::token::{self, Asking, Next, SLOWLY};
use crate::live::wire::{Lost, Said, Wire};
use reqwest::Client;
use ssp_core::archive::layout::Underlying;
use ssp_core::live::lists::Lists;
use ssp_core::live::packet::read_message;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration as Wait;
use time::{Duration, OffsetDateTime};
use tokio::time::{sleep, timeout};

const SILENT_AFTER: Duration = Duration::seconds(5);
const NO_PRICE_AFTER: Duration = Duration::seconds(30);
const LATE_AFTER: Duration = Duration::seconds(10);
const LIST_DOWNLOADED: &str = "list_downloaded";
const LIST_MISSING: &str = "list_missing";

pub struct Morning {
    pub live: Arc<Live>,
    pub settings: LiveSettings,
    pub clock: Arc<dyn Clock>,
    pub hours: Hours,
    pub each: BTreeMap<Underlying, Hours>,
    pub pause: Wait,
}

struct Heard {
    opened: OffsetDateTime,
    spoke: OffsetDateTime,
    price: Option<OffsetDateTime>,
    given: OffsetDateTime,
    cut_short: u64,
    faults: u64,
    old: u64,
    newest: u64,
}

impl Heard {
    fn from(now: OffsetDateTime) -> Self {
        Self {
            opened: now,
            spoke: now,
            price: None,
            given: now,
            cut_short: 0,
            faults: 0,
            old: 0,
            newest: 0,
        }
    }
}

fn unix(at: OffsetDateTime) -> u64 {
    at.unix_timestamp().try_into().unwrap_or(0)
}

impl Morning {
    fn waits(&self, what: For, expected: OffsetDateTime, reason: Option<&'static str>) {
        self.live.say(Line::Waiting {
            what,
            expected: Some(expected),
            reason,
        });
    }

    fn stops(&self, reason: &'static str) {
        self.live.say(Line::Stopped { reason });
    }

    async fn until(&self, at: OffsetDateTime) {
        while self.clock.now() < at {
            sleep(self.pause).await;
        }
    }

    async fn token(&self, client: &Client, refused: Option<&Secret>) -> Option<Secret> {
        let slowly = || (self.clock.now() + SLOWLY, Some(LINE_REFUSED));
        let mut asking = Asking::default();
        let (mut at, mut reason) = match refused {
            Some(_) => slowly(),
            None => (self.hours.token_from(), None),
        };
        loop {
            self.waits(For::Token, at, reason);
            self.until(at.min(self.hours.close)).await;
            let now = self.clock.now();
            if now >= self.hours.close {
                return None;
            }
            let refusal = match token::ask(client, &self.settings, now).await {
                Ok(token) if refused == Some(&token) => {
                    (at, reason) = slowly();
                    asking = Asking::default();
                    continue;
                }
                Ok(token) => return Some(token),
                Err(refusal) => refusal,
            };
            tracing::warn!("live: no access token: {refusal}");
            match asking.after(refusal, self.clock.now(), &self.hours) {
                Next::At(next) => (at, reason) = (next, Some(refusal.name())),
                Next::Never => {
                    self.stops(refusal.name());
                    return None;
                }
            }
        }
    }

    async fn lists(&self, client: &Client) -> Option<Lists> {
        let folder = &self.settings.instruments;
        let mut read = Read::default();
        self.waits(For::List, self.hours.line_from(), None);
        let refused = loop {
            let refused = read.from_the_folder(folder, self.hours.date).await;
            let new = refused.iter().filter(|error| error.is_new());
            new.for_each(|error| tracing::warn!("live: {error}"));
            if refused.is_empty() || self.clock.now() >= self.hours.list_missed_at() {
                break refused;
            }
            sleep(self.pause).await;
        };
        let gone = refused.iter().filter(|error| !error.is_new());
        gone.for_each(|error| tracing::warn!("live: {error}"));
        for list in read.missing() {
            match read.download(client, &self.settings.lists_url, list).await {
                Ok(()) => drop(self.live.warn(LIST_DOWNLOADED, list)),
                Err(error) => {
                    tracing::warn!("live: {error}");
                    self.live.warn(LIST_MISSING, list);
                }
            }
        }
        if read.is_empty() {
            self.stops(NO_LIST);
            return None;
        }
        Some(read.whole())
    }

    async fn follow(
        &self,
        wire: &mut Wire,
        book: &mut Book,
        heard: &mut Heard,
    ) -> Result<(), Lost> {
        wire.subscribe(&book.tokens()).await?;
        book.asks();
        loop {
            let said = timeout(self.pause, wire.next()).await;
            let now = self.clock.now();
            if let Ok(said) = said {
                self.take(said?, book, heard, now);
            }
            self.is_heard(heard, book.has_legs(), now)?;
            if self.hours.hold(now) && now - heard.given.max(self.hours.open) > LATE_AFTER {
                self.live.say(Line::Waiting {
                    what: For::Line,
                    expected: None,
                    reason: Some(LINE_LATE),
                });
            }
            book.keep_what_is_turned_on(unix(now));
            book.turn(unix(now));
            let asks = book.asks();
            wire.unsubscribe(&asks.unsubscribe).await?;
            wire.subscribe(&asks.subscribe).await?;
            if now >= self.hours.close {
                return Ok(());
            }
        }
    }

    fn take(&self, said: Said, book: &mut Book, heard: &mut Heard, now: OffsetDateTime) {
        heard.spoke = now;
        let bytes = match said {
            Said::Packets(bytes) => bytes,
            Said::Fault(text) => {
                heard.faults += 1;
                self.live.warn(LINE_ERROR, text);
                return;
            }
            Said::Else => return,
        };
        let Ok(message) = read_message(&bytes) else {
            heard.cut_short += 1;
            return;
        };
        let mut is_a_price = false;
        for packet in message.heard {
            heard.newest = heard.newest.max(packet.at());
            let told = book.hear(packet, unix(now));
            is_a_price |= told == Told::Price;
            heard.old += u64::from(told == Told::Old && self.hours.hold(now));
        }
        if is_a_price {
            heard.price = Some(now);
        }
        if is_a_price && book.gives(unix(now)) {
            heard.given = now;
            self.live.say(Line::Delivers { last: now });
        }
    }

    fn is_heard(&self, heard: &Heard, has_legs: bool, now: OffsetDateTime) -> Result<(), Lost> {
        let is_open = self.hours.hold(now);
        let from = |at: OffsetDateTime| at.max(self.hours.open);
        let price = from(heard.price.unwrap_or(heard.opened));
        let is_silent = is_open && now - from(heard.spoke) > SILENT_AFTER;
        let has_no_price = is_open && has_legs && now - price > NO_PRICE_AFTER;
        match is_silent || has_no_price {
            true => Err(Lost::Silent),
            false => Ok(()),
        }
    }

    async fn stands(&self, token: &Secret, book: &mut Book) -> Result<(), Lost> {
        let mut wire = Wire::open(&self.settings, token).await?;
        let mut heard = Heard::from(self.clock.now());
        let ended = self.follow(&mut wire, book, &mut heard).await;
        if heard.cut_short + heard.faults + heard.old > 0 {
            tracing::warn!(
                "live: in this opening {} messages ended early, {} said an error, {} packets were \
                 not of now; the newest packet's own time is {} seconds ago",
                heard.cut_short,
                heard.faults,
                heard.old,
                unix(self.clock.now()).saturating_sub(heard.newest)
            );
        }
        if ended.is_ok() {
            wire.close().await;
        }
        ended
    }

    async fn line(&self, client: &Client, mut token: Secret, mut book: Book) {
        let mut reopening = Reopening::default();
        self.waits(For::Line, self.hours.line_from(), None);
        self.until(self.hours.line_from()).await;
        while self.clock.now() < self.hours.close {
            reopening.opens(self.clock.now());
            let Err(lost) = self.stands(&token, &mut book).await else {
                return;
            };
            tracing::warn!("live: {lost}");
            if let Lost::Refused(_) = lost {
                let Some(another) = self.token(client, Some(&token)).await else {
                    return;
                };
                token = another;
                continue;
            }
            let again = reopening.after_a_loss(self.clock.now());
            self.waits(For::Line, again, Some(LINE_LOST));
            self.until(again.min(self.hours.close)).await;
        }
    }

    pub async fn run(self) {
        let client = match token::client() {
            Ok(client) => client,
            Err(error) => {
                tracing::warn!("live: no client for the token service: {error}");
                return self.stops(token::Refusal::Unreached.name());
            }
        };
        let Some(token) = self.token(&client, None).await else {
            return;
        };
        let Some(lists) = self.lists(&client).await else {
            return;
        };
        let book = Book::of(self.live.clone(), lists, self.each.clone());
        self.line(&client, token, book).await;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/morning.rs"]
pub(crate) mod tests;
