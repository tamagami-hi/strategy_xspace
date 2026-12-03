use super::REPLAYS;
use crate::app::{Auth, TestApp};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration as Wait;

#[derive(Default)]
pub struct Heard {
    events: Arc<Mutex<Vec<(String, Value)>>>,
    listening: Option<tokio::task::JoinHandle<()>>,
}

impl Heard {
    pub fn hang_up(&self) {
        if let Some(listening) = &self.listening {
            listening.abort();
        }
    }

    pub async fn ended(&mut self) {
        let listening = self.listening.take().unwrap();
        tokio::time::timeout(Wait::from_secs(10), listening)
            .await
            .expect("the stream is still open")
            .unwrap();
    }

    async fn opened(&self) {
        let ended = || {
            self.listening
                .as_ref()
                .is_some_and(|task| task.is_finished())
        };
        tokio::time::timeout(Wait::from_secs(10), async {
            while self.events.lock().unwrap().is_empty() && !ended() {
                tokio::time::sleep(Wait::from_millis(10)).await;
            }
        })
        .await
        .expect("the stream sent nothing and stayed open");
    }

    pub fn all(&self) -> Vec<(String, Value)> {
        self.events.lock().unwrap().clone()
    }

    pub fn kept(&self, name: &str, listed: &str) -> Vec<Value> {
        let mut kept: Vec<Value> = Vec::new();
        for (event, data) in self.all() {
            let rows = match event.as_str() {
                "history" => data[listed].as_array().cloned().unwrap_or_default(),
                heard if heard == name => vec![data],
                _ => continue,
            };
            for row in rows {
                if !kept.contains(&row) {
                    kept.push(row);
                }
            }
        }
        kept.sort_by_key(Value::to_string);
        kept
    }

    pub fn missed(&self) -> u64 {
        let histories = self.named("history");
        histories
            .iter()
            .filter_map(|history| history["missed"].as_u64())
            .sum()
    }

    pub fn named(&self, name: &str) -> Vec<Value> {
        let events = self.events.lock().unwrap();
        let named = events.iter().filter(|(event, _)| event == name);
        named.map(|(_, data)| data.clone()).collect()
    }
}

pub async fn listen(app: &TestApp, auth: &Auth, id: &str) -> Heard {
    let mut request = reqwest::Client::new().get(app.url(&format!("{REPLAYS}/{id}/stream")));
    request = request.header(
        "cf-access-jwt-assertion",
        app.token(auth.email.as_ref().unwrap()),
    );
    request = request.header(
        "cookie",
        format!("ssp_session={}", auth.cookie.as_ref().unwrap()),
    );
    let mut response = request.send().await.unwrap();
    assert_eq!(response.status(), 200);
    let events = Arc::new(Mutex::new(Vec::new()));
    let writing = events.clone();
    let listening = tokio::spawn(async move {
        let mut text = String::new();
        while let Ok(Some(chunk)) = response.chunk().await {
            text.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(end) = text.find("\n\n") {
                let block: String = text.drain(..end + 2).collect();
                let event = block.lines().find_map(|line| line.strip_prefix("event: "));
                let data = block.lines().find_map(|line| line.strip_prefix("data: "));
                if let (Some(event), Some(data)) = (event, data) {
                    let parsed = serde_json::from_str(data).unwrap();
                    writing.lock().unwrap().push((event.to_string(), parsed));
                }
            }
        }
    });
    let heard = Heard {
        events,
        listening: Some(listening),
    };
    heard.opened().await;
    heard
}

pub async fn until(heard: &Heard, name: &str, count: usize) {
    tokio::time::timeout(Wait::from_secs(10), async {
        while heard.named(name).len() < count {
            tokio::time::sleep(Wait::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no {count} {name} events"));
}

pub async fn until_state(heard: &Heard, wanted: impl Fn(&Value) -> bool) -> Value {
    tokio::time::timeout(Wait::from_secs(10), async {
        loop {
            if let Some(state) = heard.named("state").into_iter().rfind(&wanted) {
                return state;
            }
            tokio::time::sleep(Wait::from_millis(10)).await;
        }
    })
    .await
    .expect("no such state was heard")
}

pub async fn state_after(heard: &Heard, name: &str) -> Value {
    let after = |heard: &Heard| {
        let all = heard.all();
        let mut later = all.into_iter().skip_while(|(event, _)| event != name);
        later
            .find(|(event, _)| event == "state")
            .map(|(_, state)| state)
    };
    tokio::time::timeout(Wait::from_secs(10), async {
        loop {
            if let Some(state) = after(heard) {
                return state;
            }
            tokio::time::sleep(Wait::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no state after {name}"))
}

pub async fn until_at(heard: &Heard, ts: u64) {
    let at = |heard: &Heard| heard.named("state").last().map(|state| state["ts"].clone());
    tokio::time::timeout(Wait::from_secs(10), async {
        while at(heard) != Some(json!(ts)) {
            tokio::time::sleep(Wait::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no state at {ts}"));
}
