use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

pub const DEFAULT_LIMIT: i64 = 50;
pub const MAX_LIMIT: i64 = 500;
pub const EXACT_TOTAL_BELOW: i64 = 10_000;
pub const NEWEST_TAG: &str = "newest.";
const TAG_END: char = '.';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub at: OffsetDateTime,
    pub id: Uuid,
}

impl Cursor {
    pub fn encode(&self) -> String {
        let text = format!("{}.{}", self.at.unix_timestamp_nanos(), self.id.simple());
        URL_SAFE_NO_PAD.encode(text)
    }

    pub fn decode(text: &str) -> Option<Self> {
        let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
        let text = String::from_utf8(bytes).ok()?;
        let (nanos, id) = text.split_once('.')?;
        Some(Self {
            at: OffsetDateTime::from_unix_timestamp_nanos(nanos.parse().ok()?).ok()?,
            id: Uuid::try_parse(id).ok()?,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    #[default]
    Oldest,
    Newest,
}

impl Order {
    fn tag(self) -> &'static str {
        match self {
            Self::Oldest => "",
            Self::Newest => NEWEST_TAG,
        }
    }

    pub fn either<T>(self, oldest: T, newest: T) -> T {
        match self {
            Self::Oldest => oldest,
            Self::Newest => newest,
        }
    }

    pub fn untagged(self, cursor: Option<&str>) -> Result<Option<String>, PageError> {
        untagged(self.tag(), cursor)
    }

    pub fn tagged<T>(self, page: Page<T>) -> Page<T> {
        page.tagged(self.tag())
    }
}

pub fn untagged(tag: &str, cursor: Option<&str>) -> Result<Option<String>, PageError> {
    let Some(text) = cursor else {
        return Ok(None);
    };
    let rest = text.strip_prefix(tag).ok_or(PageError::Cursor)?;
    match rest.contains(TAG_END) {
        true => Err(PageError::Cursor),
        false => Ok(Some(rest.to_string())),
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PageQuery {
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PageError {
    #[error("limit is outside 1 to 500")]
    Limit,
    #[error("the cursor is not one this list gave")]
    Cursor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub limit: i64,
    pub cursor: Option<Cursor>,
}

impl PageRequest {
    pub fn parse(query: &PageQuery) -> Result<Self, PageError> {
        let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
        if !(1..=MAX_LIMIT).contains(&limit) {
            return Err(PageError::Limit);
        }
        let cursor = match &query.cursor {
            None => None,
            Some(text) => Some(Cursor::decode(text).ok_or(PageError::Cursor)?),
        };
        Ok(Self { limit, cursor })
    }

    pub fn after(&self) -> (OffsetDateTime, Uuid) {
        self.cursor
            .map_or((OffsetDateTime::UNIX_EPOCH, Uuid::nil()), |cursor| {
                (cursor.at, cursor.id)
            })
    }

    pub fn fetch_limit(&self) -> i64 {
        self.limit + 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
    pub total: Option<i64>,
}

impl<T> Page<T> {
    pub fn from_rows(
        mut rows: Vec<T>,
        request: &PageRequest,
        total: i64,
        cursor_of: impl Fn(&T) -> Cursor,
    ) -> Self {
        let more = rows.len() as i64 > request.limit;
        rows.truncate(request.limit as usize);
        let next_cursor = if more {
            rows.last().map(|row| cursor_of(row).encode())
        } else {
            None
        };
        Self {
            items: rows,
            next_cursor,
            total: (total < EXACT_TOTAL_BELOW).then_some(total),
        }
    }

    pub fn tagged(self, tag: &str) -> Self {
        Self {
            next_cursor: self.next_cursor.map(|cursor| format!("{tag}{cursor}")),
            ..self
        }
    }

    pub fn map<U>(self, convert: impl Fn(T) -> U) -> Page<U> {
        Page {
            items: self.items.into_iter().map(convert).collect(),
            next_cursor: self.next_cursor,
            total: self.total,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/db/page.rs"]
mod tests;
