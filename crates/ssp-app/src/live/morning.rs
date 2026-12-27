use crate::clock::Clock;
use crate::config::Secret;
use crate::live::desk::Live;
use crate::live::hours::Hours;
use crate::live::line::Book;
use crate::live::lists::Read;
use crate::live::reopening::Reopening;
use crate::live::settings::LiveSettings;
use crate::live::standing::{For, LINE_LOST, Line};
use crate::live::token::{self, Asking, Next};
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
const NO_LIST: &str = "no_list";
const LINE_REFUSED: &str = "line_refused";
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

struct Standing {
    opened: OffsetDateTime,
    spoke: OffsetDateTime,
    price: Option<OffsetDateTime>,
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

    async fn token(&self, client: &Client) -> Option<Secret> {
        let mut asking = Asking::default();
        let (mut at, mut reason) = (self.hours.token_from(), None);
        loop {
            self.waits(For::Token, at, reason);
            self.until(at).await;
            let now = self.clock.now();
            let refusal = match token::ask(client, &self.settings, now).await {
                Ok(token) => return Some(token),
                Err(refusal) => refusal,
            };
            tracing::warn!("live: no access token: {refusal}");
            match asking.after(refusal, self.clock.now(), self.hours.open) {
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
            if refused.is_empty() || self.clock.now() >= self.hours.list_missed_at() {
                break refused;
            }
            sleep(self.pause).await;
        };
        for error in refused {
            tracing::warn!("live: {error}");
        }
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

    async fn follow(&self, wire: &mut Wire, book: &mut Book) -> Result<(), Lost> {
        let now = self.clock.now();
        let mut standing = Standing {
            opened: now,
            spoke: now,
            price: None,
        };
        wire.subscribe(&book.tokens()).await?;
        book.asks();
        loop {
            let said = timeout(self.pause, wire.next()).await;
            let now = self.clock.now();
            if let Ok(said) = said {
                self.take(said?, book, &mut standing, now);
            }
            self.is_heard(&standing, book.has_legs(), now)?;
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

    fn take(&self, said: Said, book: &mut Book, standing: &mut Standing, now: OffsetDateTime) {
        standing.spoke = now;
        let bytes = match said {
            Said::Packets(bytes) => bytes,
            Said::Fault => return tracing::warn!("live: the line sent a message of an error"),
            Said::Else => return,
        };
        let message = match read_message(&bytes) {
            Ok(message) => message,
            Err(error) => {
                tracing::warn!("live: {error}");
                return;
            }
        };
        let mut is_a_price = false;
        for heard in message.heard {
            is_a_price |= book.hear(heard, unix(now));
        }
        if is_a_price {
            standing.price = Some(now);
            self.live.say(Line::Delivers { last: now });
        }
    }

    fn is_heard(
        &self,
        standing: &Standing,
        has_legs: bool,
        now: OffsetDateTime,
    ) -> Result<(), Lost> {
        let is_open = self.hours.hold(now);
        let from = |at: OffsetDateTime| at.max(self.hours.open);
        let price = from(standing.price.unwrap_or(standing.opened));
        let is_silent = is_open && now - from(standing.spoke) > SILENT_AFTER;
        let has_no_price = is_open && has_legs && now - price > NO_PRICE_AFTER;
        match is_silent || has_no_price {
            true => Err(Lost::Silent),
            false => Ok(()),
        }
    }

    async fn line(&self, token: &Secret, mut book: Book) {
        let mut reopening = Reopening::default();
        self.waits(For::Line, self.hours.line_from(), None);
        self.until(self.hours.line_from()).await;
        while self.clock.now() < self.hours.close {
            reopening.opens(self.clock.now());
            let lost = match Wire::open(&self.settings, token).await {
                Ok(mut wire) => match self.follow(&mut wire, &mut book).await {
                    Ok(()) => return wire.close().await,
                    Err(lost) => lost,
                },
                Err(lost) => lost,
            };
            tracing::warn!("live: {lost}");
            if let Lost::Refused(_) = lost {
                return self.stops(LINE_REFUSED);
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
        let Some(token) = self.token(&client).await else {
            return;
        };
        let Some(lists) = self.lists(&client).await else {
            return;
        };
        let book = Book::of(self.live.clone(), lists, self.each.clone());
        self.line(&token, book).await;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/morning.rs"]
pub(crate) mod tests;
