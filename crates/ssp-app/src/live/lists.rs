use reqwest::Client;
use reqwest::header::ACCEPT_ENCODING;
use ssp_core::live::lists::{ListError, Lists, lists_wanted};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration as Wait;
use std::time::SystemTime;
use time::Date;

const MOST_LIST_BYTES: usize = 32 * 1024 * 1024;
const LIST_WITHIN: Wait = Wait::from_secs(30);

#[derive(Debug, thiserror::Error)]
pub enum NoList {
    #[error("the {0} list of the day is not there")]
    NotThere(&'static str),
    #[error("the {0} list of the day cannot be read: {1}")]
    Unread(&'static str, String),
    #[error("the {0} list of the day is the one that could not be read")]
    AsBefore(&'static str),
    #[error(transparent)]
    Refused(#[from] ListError),
    #[error("the {0} list was not downloaded: {1}")]
    NotDownloaded(&'static str, &'static str),
}

impl NoList {
    pub fn is_new(&self) -> bool {
        !matches!(self, Self::NotThere(_) | Self::AsBefore(_))
    }
}

#[derive(Debug, Default)]
pub struct Read {
    held: BTreeMap<&'static str, Lists>,
    looked_at: BTreeMap<&'static str, (u64, Option<SystemTime>)>,
}

async fn parsed(list: &'static str, bytes: Vec<u8>) -> Result<Lists, NoList> {
    let read = tokio::task::spawn_blocking(move || Lists::read(list, &bytes));
    let read = read
        .await
        .map_err(|error| NoList::Unread(list, error.to_string()))??;
    if read.skipped() > 0 {
        let rows = read.skipped();
        tracing::warn!("live: {rows} rows of the {list} list cannot be used");
    }
    Ok(read)
}

async fn seen(path: &Path) -> std::io::Result<(u64, Option<SystemTime>)> {
    let held = tokio::fs::metadata(path).await?;
    Ok((held.len(), held.modified().ok()))
}

impl Read {
    pub fn missing(&self) -> Vec<&'static str> {
        let wanted = lists_wanted().into_iter();
        wanted
            .filter(|list| !self.held.contains_key(list))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    pub fn whole(self) -> Lists {
        self.held.into_values().fold(Lists::default(), Lists::with)
    }

    pub async fn from_the_folder(&mut self, folder: &Path, today: Date) -> Vec<NoList> {
        let mut refused = Vec::new();
        for list in self.missing() {
            let path = folder.join(today.to_string()).join(format!("{list}.csv"));
            let stands = seen(&path).await;
            if let Ok(stands) = &stands
                && self.looked_at.insert(list, *stands) == Some(*stands)
            {
                refused.push(NoList::AsBefore(list));
                continue;
            }
            let read = match tokio::fs::read(path).await {
                Ok(bytes) => parsed(list, bytes).await,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    Err(NoList::NotThere(list))
                }
                Err(error) => Err(NoList::Unread(list, error.to_string())),
            };
            match read {
                Ok(lists) => drop(self.held.insert(list, lists)),
                Err(error) => refused.push(error),
            }
        }
        refused
    }

    pub async fn download(
        &mut self,
        client: &Client,
        url: &str,
        list: &'static str,
    ) -> Result<(), NoList> {
        let not = |why| NoList::NotDownloaded(list, why);
        let request = client.get(format!("{url}/{list}")).timeout(LIST_WITHIN);
        let request = request.header(ACCEPT_ENCODING, "identity");
        let mut response = request.send().await.map_err(|_| not("no answer"))?;
        if !response.status().is_success() {
            return Err(not("refused"));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| not("cut short"))? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > MOST_LIST_BYTES {
                return Err(not("it does not end"));
            }
        }
        self.held.insert(list, parsed(list, bytes).await?);
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/lists.rs"]
pub(crate) mod tests;
