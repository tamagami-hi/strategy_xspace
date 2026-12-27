use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

pub const LONGEST_WAIT: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Held {
    heads: Vec<String>,
    asked: Vec<Value>,
    refuses: Option<u16>,
    lines: Vec<UnboundedSender<Message>>,
    marks: u32,
    read: Vec<Vec<u8>>,
}

#[derive(Clone)]
pub struct Ticker {
    addr: SocketAddr,
    held: Arc<Mutex<Held>>,
}

async fn head_of(stream: &TcpStream) -> String {
    let mut bytes = vec![0; 4096];
    loop {
        let length = stream.peek(&mut bytes).await.unwrap_or(0);
        let head = String::from_utf8_lossy(&bytes[..length]).into_owned();
        if head.contains("\r\n\r\n") || length == 0 {
            return head;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

async fn stand(stream: TcpStream, held: Arc<Mutex<Held>>, mut said: UnboundedReceiver<Message>) {
    let Ok(mut socket) = accept_async(stream).await else {
        return;
    };
    loop {
        tokio::select! {
            message = said.recv() => match message {
                Some(message) => drop(socket.send(message).await),
                None => return,
            },
            asked = socket.next() => match asked {
                Some(Ok(Message::Text(text))) => {
                    held.lock().unwrap().asked.push(serde_json::from_str(&text).unwrap());
                }
                Some(Ok(Message::Pong(mark))) => held.lock().unwrap().read.push(mark.to_vec()),
                Some(Ok(_)) => {}
                _ => return,
            },
        }
    }
}

impl Ticker {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ticker = Self {
            addr: listener.local_addr().unwrap(),
            held: Arc::default(),
        };
        let held = ticker.held.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let head = head_of(&stream).await;
                let (line, said) = unbounded_channel();
                let refuses = {
                    let mut held = held.lock().unwrap();
                    held.heads.push(head);
                    if held.refuses.is_none() {
                        held.lines.push(line);
                    }
                    held.refuses
                };
                if let Some(status) = refuses {
                    let answer = format!("HTTP/1.1 {status} No\r\ncontent-length: 0\r\n\r\n");
                    stream.write_all(answer.as_bytes()).await.unwrap();
                    continue;
                }
                tokio::spawn(stand(stream, held.clone(), said));
            }
        });
        ticker
    }

    pub fn url(&self) -> String {
        format!("ws://{}", self.addr)
    }

    pub fn heads(&self) -> Vec<String> {
        self.held.lock().unwrap().heads.clone()
    }

    pub fn asked(&self) -> Vec<Value> {
        self.held.lock().unwrap().asked.clone()
    }

    pub fn refuse(&self, status: Option<u16>) {
        self.held.lock().unwrap().refuses = status;
    }

    pub async fn tell(&self, message: Message) {
        let mark = {
            let mut held = self.held.lock().unwrap();
            held.marks += 1;
            held.marks.to_be_bytes().to_vec()
        };
        self.send(message);
        self.send(Message::Ping(mark.clone().into()));
        let until = Instant::now() + LONGEST_WAIT;
        while !self.held.lock().unwrap().read.contains(&mark) {
            assert!(Instant::now() < until, "a message was never read");
            tokio::time::sleep(Duration::from_micros(200)).await;
        }
    }

    fn send(&self, message: Message) {
        let lines = &mut self.held.lock().unwrap().lines;
        lines.retain(|line| line.send(message.clone()).is_ok());
    }

    pub fn drop_the_lines(&self) {
        self.held.lock().unwrap().lines.clear();
    }
}
