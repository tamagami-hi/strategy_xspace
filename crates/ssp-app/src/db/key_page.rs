use crate::db::page::{EXACT_TOTAL_BELOW, Page, PageError, PageQuery, PageRequest};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

pub struct KeyPage {
    request: PageRequest,
    namespace: &'static str,
    pub after: Option<String>,
}

impl KeyPage {
    pub fn parse(
        query: &PageQuery,
        namespace: &'static str,
        valid: impl Fn(&str) -> bool,
    ) -> Result<Self, PageError> {
        let request = PageRequest::parse(&PageQuery {
            limit: query.limit,
            cursor: None,
        })?;
        let after = match &query.cursor {
            None => None,
            Some(cursor) => {
                let bytes = URL_SAFE_NO_PAD
                    .decode(cursor)
                    .map_err(|_| PageError::Cursor)?;
                let text = String::from_utf8(bytes).map_err(|_| PageError::Cursor)?;
                let (kind, key) = text.split_once(':').ok_or(PageError::Cursor)?;
                if kind != namespace || !valid(key) {
                    return Err(PageError::Cursor);
                }
                Some(key.to_string())
            }
        };
        Ok(Self {
            request,
            namespace,
            after,
        })
    }

    pub fn fetch_limit(&self) -> i64 {
        self.request.fetch_limit()
    }

    pub fn finish<T>(
        &self,
        mut rows: Vec<T>,
        total: i64,
        key_of: impl Fn(&T) -> String,
    ) -> Page<T> {
        let more = rows.len() as i64 > self.request.limit;
        rows.truncate(self.request.limit as usize);
        let next_cursor = if more {
            rows.last()
                .map(|row| URL_SAFE_NO_PAD.encode(format!("{}:{}", self.namespace, key_of(row))))
        } else {
            None
        };
        Page {
            items: rows,
            next_cursor,
            total: (total < EXACT_TOTAL_BELOW).then_some(total),
        }
    }
}
