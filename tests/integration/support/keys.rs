use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::{KeyPair, KeySize, PublicKeyComponents};
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};
use axum::Router;
use axum::extract::State;
use axum::routing::get;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::net::TcpListener;

pub const AUDIENCE: &str = "app-audience-tag";
pub const FEED_AUDIENCE: &str = "feed-audience-tag";

fn pair(slot: &'static OnceLock<KeyPair>) -> &'static KeyPair {
    slot.get_or_init(|| KeyPair::generate(KeySize::Rsa2048).unwrap())
}

pub fn team_pair() -> &'static KeyPair {
    static PAIR: OnceLock<KeyPair> = OnceLock::new();
    pair(&PAIR)
}

pub fn other_pair() -> &'static KeyPair {
    static PAIR: OnceLock<KeyPair> = OnceLock::new();
    pair(&PAIR)
}

pub fn jwk(kid: &str, pair: &KeyPair) -> Value {
    let components = PublicKeyComponents::<Vec<u8>>::from(pair.public_key());
    json!({
        "kid": kid, "kty": "RSA", "alg": "RS256", "use": "sig",
        "n": URL_SAFE_NO_PAD.encode(components.n),
        "e": URL_SAFE_NO_PAD.encode(components.e),
    })
}

pub fn sign(kid: &str, pair: &KeyPair, claims: &Value) -> String {
    let header = json!({"alg": "RS256", "kid": kid, "typ": "JWT"});
    let message = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let mut signature = vec![0; pair.public_modulus_len()];
    pair.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        message.as_bytes(),
        &mut signature,
    )
    .unwrap();
    format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature))
}

#[derive(Clone)]
struct Served {
    keys: Arc<Mutex<Value>>,
    hits: Arc<AtomicUsize>,
}

pub struct Jwks {
    pub team_domain: String,
    served: Served,
}

impl Jwks {
    pub async fn start() -> Self {
        let served = Served {
            keys: Arc::new(Mutex::new(
                json!({"keys": [jwk("team-key-1", team_pair())]}),
            )),
            hits: Arc::new(AtomicUsize::new(0)),
        };
        let router = Router::new()
            .route("/cdn-cgi/access/certs", get(certs))
            .with_state(served.clone());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Self {
            team_domain: format!("http://{addr}"),
            served,
        }
    }

    pub fn hits(&self) -> usize {
        self.served.hits.load(Ordering::SeqCst)
    }

    pub fn serve(&self, keys: Value) {
        *self.served.keys.lock().unwrap() = keys;
    }

    pub fn token(&self, email: &str, now_unix: i64) -> String {
        sign("team-key-1", team_pair(), &self.claims(email, now_unix))
    }

    pub fn claims(&self, email: &str, now_unix: i64) -> Value {
        json!({
            "aud": [AUDIENCE], "iss": self.team_domain, "email": email,
            "exp": now_unix + 3600, "iat": now_unix - 5, "nbf": now_unix - 5, "type": "app",
        })
    }
}

async fn certs(State(served): State<Served>) -> axum::Json<Value> {
    served.hits.fetch_add(1, Ordering::SeqCst);
    axum::Json(served.keys.lock().unwrap().clone())
}
