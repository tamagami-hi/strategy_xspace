use crate::config::Secret;
use crate::live::settings::LiveSettings;
use futures_util::{SinkExt, StreamExt};
use reqwest::Url;
use serde_json::json;
use std::time::Duration as Wait;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{Bytes, Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async_with_config};

const OPENED_WITHIN: Wait = Wait::from_secs(10);
const SENT_WITHIN: Wait = Wait::from_secs(5);
const MOST_MESSAGE_BYTES: usize = 4 * 1024 * 1024;
const VERSION_HEADER: &str = "X-Kite-Version";
const VERSION: &str = "3";
const ERROR: &str = "\"error\"";
const REFUSED: [u16; 3] = [400, 401, 403];

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Lost {
    #[error("the line refused the token (HTTP {0})")]
    Refused(u16),
    #[error("the line was not opened")]
    NotOpened,
    #[error("the line was closed")]
    Closed,
    #[error("the line has been silent")]
    Silent,
}

pub struct Wire(WebSocketStream<MaybeTlsStream<TcpStream>>);

#[derive(Debug, PartialEq, Eq)]
pub enum Said {
    Packets(Bytes),
    Fault,
    Else,
}

impl Wire {
    pub async fn open(settings: &LiveSettings, token: &Secret) -> Result<Self, Lost> {
        let keys = [
            ("api_key", settings.api_key.0.as_str()),
            ("access_token", token.0.as_str()),
        ];
        let address = Url::parse_with_params(&settings.ticker_url, keys);
        let address = address.map_err(|_| Lost::NotOpened)?;
        let request = address.as_str().into_client_request();
        let mut request = request.map_err(|_| Lost::NotOpened)?;
        let version = HeaderValue::from_static(VERSION);
        request.headers_mut().insert(VERSION_HEADER, version);
        let limits = WebSocketConfig::default()
            .max_message_size(Some(MOST_MESSAGE_BYTES))
            .max_frame_size(Some(MOST_MESSAGE_BYTES));
        let opening = connect_async_with_config(request, Some(limits), true);
        match timeout(OPENED_WITHIN, opening).await {
            Ok(Ok((socket, _))) => Ok(Self(socket)),
            Ok(Err(Error::Http(answer))) if REFUSED.contains(&answer.status().as_u16()) => {
                Err(Lost::Refused(answer.status().as_u16()))
            }
            _ => Err(Lost::NotOpened),
        }
    }

    async fn send(&mut self, request: serde_json::Value) -> Result<(), Lost> {
        let message = Message::text(request.to_string());
        match timeout(SENT_WITHIN, self.0.send(message)).await {
            Ok(Ok(())) => Ok(()),
            _ => Err(Lost::Closed),
        }
    }

    pub async fn subscribe(&mut self, tokens: &[u32]) -> Result<(), Lost> {
        if tokens.is_empty() {
            return Ok(());
        }
        self.send(json!({"a": "subscribe", "v": tokens})).await?;
        self.send(json!({"a": "mode", "v": ["full", tokens]})).await
    }

    pub async fn unsubscribe(&mut self, tokens: &[u32]) -> Result<(), Lost> {
        match tokens.is_empty() {
            true => Ok(()),
            false => self.send(json!({"a": "unsubscribe", "v": tokens})).await,
        }
    }

    pub async fn next(&mut self) -> Result<Said, Lost> {
        match self.0.next().await {
            Some(Ok(Message::Binary(bytes))) => Ok(Said::Packets(bytes)),
            Some(Ok(Message::Close(_)) | Err(_)) | None => Err(Lost::Closed),
            Some(Ok(Message::Text(text))) if text.contains(ERROR) => Ok(Said::Fault),
            Some(Ok(_)) => Ok(Said::Else),
        }
    }

    pub async fn close(mut self) {
        if timeout(SENT_WITHIN, self.0.close(None)).await.is_err() {
            tracing::debug!("live: the line did not take its close in time");
        }
    }
}
