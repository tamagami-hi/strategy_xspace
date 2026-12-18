use crate::admin::users::page_request;
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::caller::Caller;
use crate::db::job_list::{self, ListOrder, ListedJob};
use crate::db::page::{Page, PageQuery};
use crate::db::sessions;
use crate::http::AppState;
use crate::http::analysis_list::subjects;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use crate::http::limits::GuardedStream;
use crate::jobs::hold::{self, Hold};
use crate::jobs::queue::{self, JobRow};
use crate::jobs::titles::title;
use axum::Json;
use axum::extract::State;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::convert::Infallible;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

pub const STREAM_TICK: Duration = Duration::from_secs(1);

#[derive(Debug, Default, Deserialize)]
pub struct JobsQuery {
    pub status: Option<String>,
    pub order: Option<ListOrder>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

pub fn view(row: &JobRow, hold: &Hold) -> Value {
    let held = row.status == "queued" && hold.holds_work();
    json!({
        "job_id": row.id,
        "kind": row.kind,
        "target": row.target.0,
        "status": row.status,
        "progress": row.progress.as_ref().map(|progress| &progress.0),
        "reason": row.last_reason,
        "starts_after_ts": hold.held_until.filter(|_| held).map(unix_ms),
        "error": row.error,
        "created_ts": unix_ms(row.created_at),
        "started_ts": row.started_at.map(unix_ms),
        "finished_ts": row.finished_at.map(unix_ms),
    })
}

pub async fn market_status(
    State(state): State<AppState>,
    signed: SignedIn,
) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let hold = hold::current(pool, state.clock.now())
        .await
        .map_err(ApiError::internal)?;
    let caller = Caller::of(&signed);
    let owner = (!caller.admin).then_some(caller.id);
    let held_jobs = if hold.holds_work() {
        queue::queued_count(pool, owner).await?
    } else {
        0
    };
    let holidays_entered: bool =
        sqlx::query_scalar("select exists (select 1 from exchange_holidays)")
            .fetch_one(pool)
            .await?;
    Ok(Json(json!({
        "trading_day": hold.hours.trading_day,
        "session_open": hold.session_open(),
        "opens_ts": hold.opens.map(unix_ms),
        "closes_ts": hold.closes.map(unix_ms),
        "hold_on": hold.switched_on,
        "work_held": hold.holds_work(),
        "held_jobs": held_jobs,
        "queued_work_starts_ts": hold.starts_after().map(unix_ms),
        "holidays_entered": holidays_entered,
    })))
}

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
    Params(query): Params<JobsQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let pool = state.pool()?;
    let order = query.order.unwrap_or_default();
    let cursor = job_list::untagged(order, query.cursor.as_deref()).map_err(|error| {
        ApiError::validation(
            error.to_string(),
            vec![detail("limit or cursor", "invalid")],
        )
    })?;
    let page = PageQuery {
        limit: query.limit,
        cursor,
    };
    let statuses: Option<Vec<String>> = query.status.as_deref().map(|text| {
        text.split(',')
            .map(|part| part.trim().to_string())
            .collect()
    });
    let request = page_request(&page)?;
    let rows = job_list::owned(pool, signed.user.id, statuses.as_deref(), order, &request).await?;
    let hold = hold::current(pool, state.clock.now())
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(rows.map(|row| listed(&row, &hold))))
}

fn listed(row: &ListedJob, hold: &Hold) -> Value {
    let analysis = match (&row.subject_kind, &row.analysis_kind) {
        (Some(subject_kind), Some(kind)) => {
            let ids = row.subject_ids.as_deref().unwrap_or_default();
            json!({
                "subject_kind": subject_kind,
                "subjects": subjects(ids, &row.subject_names),
                "title": title(&row.job.kind, kind),
            })
        }
        _ => Value::Null,
    };
    let mut job = view(&row.job, hold);
    job["analysis"] = analysis;
    job
}

pub async fn stream(State(state): State<AppState>, signed: SignedIn) -> Result<Response, ApiError> {
    state.pool()?;
    let permit = state.limits.stream(&signed.session.id_hash)?;
    let (sender, receiver) = mpsc::channel(64);
    let task = tokio::spawn(feed(state, signed, sender));
    let stream = GuardedStream::new(ReceiverStream::new(receiver), permit, task);
    let events = Sse::new(stream).keep_alive(KeepAlive::default());
    Ok(events.into_response())
}

async fn feed(state: AppState, signed: SignedIn, sender: mpsc::Sender<Result<Event, Infallible>>) {
    let Ok(pool) = state.pool().cloned() else {
        return;
    };
    let since = state.clock.now();
    let mut seen: HashMap<Uuid, Value> = HashMap::new();
    loop {
        let now = state.clock.now();
        let live = sessions::by_hash(&pool, &signed.session.id_hash).await;
        if !matches!(live, Ok(Some(session)) if session.live_at(now)) {
            return;
        }
        let (Ok(hold), Ok(rows)) = (
            hold::current(&pool, now).await,
            queue::changed_since(&pool, signed.user.id, since).await,
        ) else {
            return;
        };
        for row in rows {
            let job = view(&row, &hold);
            if seen.get(&row.id) == Some(&job) {
                continue;
            }
            let Ok(event) = Event::default().event("job").json_data(&job) else {
                continue;
            };
            if sender.send(Ok(event)).await.is_err() {
                return;
            }
            seen.insert(row.id, job);
        }
        tokio::select! {
            () = sender.closed() => return,
            () = tokio::time::sleep(STREAM_TICK) => {}
        }
    }
}
