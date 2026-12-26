use aws_lc_rs::hmac;
use data_encoding::BASE32_NOPAD;
use std::fmt;
use time::{Duration, OffsetDateTime};

const STEP_SECONDS: i64 = 30;
const PAST_THE_STEP: i64 = 1;
const FEWEST_BYTES: usize = 10;
const SIX_DIGITS: u32 = 1_000_000;

#[derive(Clone, PartialEq, Eq)]
pub struct Seed(Vec<u8>);

impl fmt::Debug for Seed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Seed(…)")
    }
}

fn step_at(now: OffsetDateTime) -> i64 {
    now.unix_timestamp().div_euclid(STEP_SECONDS)
}

pub fn next_step(now: OffsetDateTime) -> OffsetDateTime {
    let starts = (step_at(now) + 1) * STEP_SECONDS;
    now + Duration::seconds(starts + PAST_THE_STEP - now.unix_timestamp())
}

impl Seed {
    pub fn read(text: &str) -> Result<Self, &'static str> {
        let letters: String = text.split_whitespace().collect::<String>().to_uppercase();
        let bytes = BASE32_NOPAD
            .decode(letters.trim_end_matches('=').as_bytes())
            .map_err(|_| "it is not base32")?;
        match bytes.len() >= FEWEST_BYTES {
            true => Ok(Self(bytes)),
            false => Err("it is shorter than 80 bits"),
        }
    }

    pub fn code_at(&self, now: OffsetDateTime) -> String {
        let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, &self.0);
        let tag = hmac::sign(&key, &step_at(now).to_be_bytes());
        let digest = tag.as_ref();
        let from = usize::from(digest[digest.len() - 1] & 0x0f);
        let taken = digest[from..from + 4]
            .iter()
            .fold(0_u32, |held, byte| held << 8 | u32::from(*byte));
        format!("{:06}", (taken & 0x7fff_ffff) % SIX_DIGITS)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/code.rs"]
mod tests;
