use crate::admin::costs::{change as changed, rebuild_catalogue, record};
use crate::admin::rates::{date_of, refused, text_of};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::Admin;
use crate::db::admin_rows::RowError;
use crate::db::stock_splits::{self, NewSplit, Seen, SplitRow};
use crate::http::AppState;
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Body, Ids};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use ssp_core::splits::{SplitEvent, SplitKind};

const KIND: &str = "stock_split";
const MOST_SHARES: i32 = 10_000;
const FACTOR_PLACES: usize = 6;
const FACTOR_UNIT: i32 = 1_000_000;
const LEAST_FACTOR: i32 = 1_020_000;
const MOST_FACTOR: i32 = 100 * FACTOR_UNIT;
const FACTOR: &str = "a number from 1.02 to 100 with at most 6 decimals, such as 1.0888";
const BY_FACTOR: &str = "a rights issue or a demerger takes a factor in place of shares";
const CHANGED: &str =
    "the split was confirmed or changed meanwhile: read it as it is now, then confirm it";
const TWO_EVENTS: &str = "two events of one stock on one day are not supported yet";
const AN_EVENT: &str = "split, for a rights issue or a demerger, never bonus";
const CONFIRMED: &str =
    "a confirmed split is not changed: remove it and enter it again if it is wrong";

#[derive(Debug, Deserialize)]
pub struct SplitFields {
    pub symbol: String,
    pub first_day: String,
    pub new_shares: Option<i64>,
    pub old_shares: Option<i64>,
    pub kind: Option<String>,
    pub event: Option<String>,
    pub factor: Option<String>,
    pub source: String,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SeenFields {
    pub first_day: String,
    pub new_shares: i64,
    pub old_shares: i64,
    pub kind: Option<String>,
    pub event: Option<String>,
}

pub fn view(row: &SplitRow) -> Value {
    let by = |name: &Option<String>| name.as_ref().map(|name| json!({ "username": name }));
    json!({
        "id": row.id,
        "symbol": row.symbol,
        "first_day": row.first_day.to_string(),
        "new_shares": row.new_shares,
        "old_shares": row.old_shares,
        "kind": row.kind,
        "event": row.event,
        "source": row.source,
        "note": row.note,
        "entered_by": by(&row.entered_by_username),
        "entered_ts": unix_ms(row.entered_at),
        "confirmed_by": by(&row.confirmed_by_username),
        "confirmed_ts": row.confirmed_at.map(unix_ms),
    })
}

fn shares_of(field: &str, (shares, most): (i64, i32), problems: &mut Vec<Detail>) -> i32 {
    let known = i32::try_from(shares).ok();
    let known = known.filter(|shares| (1..=most).contains(shares));
    known.unwrap_or_else(|| {
        let words = format!("a whole number from 1 to {most}");
        problems.push(detail(field, &words));
        1
    })
}

fn kind_of(named: Option<&str>, problems: &mut Vec<Detail>) -> Option<SplitKind> {
    let kind = SplitKind::from_name(named?.trim());
    if kind.is_none() {
        problems.push(detail("kind", "split or bonus"));
    }
    kind
}

fn event_of(named: Option<&str>, problems: &mut Vec<Detail>) -> Option<SplitEvent> {
    let event = SplitEvent::from_name(named?.trim());
    if event.is_none() {
        problems.push(detail("event", "rights or demerger"));
    }
    event
}

fn millionths(text: &str) -> Option<i32> {
    let (whole, places) = text.trim().split_once('.').unwrap_or((text.trim(), "0"));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(whole) || !digits(places) || places.len() > FACTOR_PLACES {
        return None;
    }
    let fraction: i32 = format!("{places:0<FACTOR_PLACES$}").parse().ok()?;
    let whole: i32 = whole.parse().ok()?;
    let factor = whole.checked_mul(FACTOR_UNIT)?.checked_add(fraction)?;
    (LEAST_FACTOR..=MOST_FACTOR)
        .contains(&factor)
        .then_some(factor)
}

fn ratio_of(fields: &SplitFields, event: bool, problems: &mut Vec<Detail>) -> (i32, i32) {
    let factor = fields.factor.as_deref();
    if event {
        for (path, given) in [
            ("new_shares", fields.new_shares),
            ("old_shares", fields.old_shares),
        ] {
            if given.is_some() {
                problems.push(detail(path, BY_FACTOR));
            }
        }
        let known = factor.and_then(millionths).unwrap_or_else(|| {
            problems.push(detail("factor", FACTOR));
            LEAST_FACTOR
        });
        return (known, FACTOR_UNIT);
    }
    if factor.is_some() {
        let words = "only a rights issue or a demerger takes a factor";
        problems.push(detail("factor", words));
    }
    let mut shares = |field: &str, given: Option<i64>| {
        shares_of(field, (given.unwrap_or_default(), MOST_SHARES), problems)
    };
    let new = shares("new_shares", fields.new_shares);
    (new, shares("old_shares", fields.old_shares))
}

fn seen_of(fields: &SeenFields) -> Result<Seen, ApiError> {
    let mut problems = Vec::new();
    let first_day = date_of("first_day", &fields.first_day, &mut problems);
    let new_shares = shares_of("new_shares", (fields.new_shares, i32::MAX), &mut problems);
    let old_shares = shares_of("old_shares", (fields.old_shares, i32::MAX), &mut problems);
    let kind = kind_of(fields.kind.as_deref(), &mut problems);
    let event = event_of(fields.event.as_deref(), &mut problems);
    if fields.kind.is_none() {
        problems.push(detail("kind", "split or bonus, to confirm it"));
    }
    if event.is_some() && kind == Some(SplitKind::Bonus) {
        problems.push(detail("kind", AN_EVENT));
    }
    match (first_day, kind) {
        (Some(first_day), Some(kind)) if problems.is_empty() => Ok(Seen {
            first_day,
            new_shares,
            old_shares,
            kind,
            event,
        }),
        _ => Err(refused(problems)),
    }
}

fn divisor(one: i32, other: i32) -> i32 {
    match other {
        0 => one,
        _ => divisor(other, one % other),
    }
}

fn checked(fields: &SplitFields) -> Result<NewSplit<'_>, ApiError> {
    let mut problems = Vec::new();
    let symbol = text_of("symbol", &fields.symbol, &mut problems);
    let first_day = date_of("first_day", &fields.first_day, &mut problems);
    let event = event_of(fields.event.as_deref(), &mut problems);
    let (new, old) = ratio_of(fields, fields.event.is_some(), &mut problems);
    let kind = kind_of(fields.kind.as_deref(), &mut problems);
    if event.is_some() && kind == Some(SplitKind::Bonus) {
        problems.push(detail("kind", "none, for a rights issue or a demerger"));
    }
    if problems.is_empty() && new == old {
        problems.push(detail(
            "new_shares",
            "not the same number as the old shares",
        ));
    }
    if problems.is_empty() && kind == Some(SplitKind::Bonus) && new < old {
        problems.push(detail(
            "new_shares",
            "more than the old shares, for a bonus",
        ));
    }
    let source = text_of("source", &fields.source, &mut problems);
    let common = divisor(new, old);
    match first_day {
        Some(first_day) if problems.is_empty() => Ok(NewSplit {
            symbol,
            first_day,
            new_shares: new / common,
            old_shares: old / common,
            kind: event.map_or(kind, |_| Some(SplitKind::Split)),
            event,
            source,
            note: fields.note.as_deref().map_or("", str::trim),
        }),
        _ => Err(refused(problems)),
    }
}

async fn known(connection: &mut PgConnection, split: &NewSplit<'_>) -> Result<(), ApiError> {
    if stock_splits::is_listed(connection, split.symbol).await? {
        return Ok(());
    }
    let words = format!("no lot of a stock named {} is known", split.symbol);
    Err(refused(vec![detail("symbol", &words)]))
}

async fn found(connection: &mut PgConnection, id: i64) -> Result<SplitRow, ApiError> {
    let row = stock_splits::one(connection, id).await?;
    row.ok_or_else(ApiError::not_found)
}

fn as_it_is(row: &SplitRow) -> Value {
    let state = match row.confirmed_at {
        Some(_) => "confirmed",
        None => "not confirmed",
    };
    let named = row.event.as_deref().or(row.kind.as_deref());
    let problem = format!(
        "now {} for {} on {}, {}, {state}",
        row.new_shares,
        row.old_shares,
        row.first_day,
        named.unwrap_or("split or bonus")
    );
    json!({ "path": row.symbol, "problem": problem, "row": view(row) })
}

fn twice(error: RowError, split: &NewSplit<'_>) -> ApiError {
    match error {
        RowError::Taken => ApiError::conflict(format!(
            "{} has a row on {} already, and {TWO_EVENTS}",
            split.symbol, split.first_day
        )),
        RowError::Database(error) => error.into(),
    }
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = stock_splits::list(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<SplitFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let split = checked(&fields)?;
    let mut transaction = state.pool()?.begin().await?;
    known(&mut transaction, &split).await?;
    let (by, now) = ((Some(admin.user.id), None), state.clock.now());
    let id = stock_splits::insert(&mut transaction, &split, by, now)
        .await
        .map_err(|error| twice(error, &split))?;
    let entered = view(&found(&mut transaction, id).await?);
    let (action, detail) = ("stock_split_entered", Some(entered.clone()));
    record(&mut transaction, &state, &admin, action, (KIND, id), detail).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok((StatusCode::CREATED, Json(entered)))
}

pub async fn change(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
    Body(fields): Body<SplitFields>,
) -> Result<Json<Value>, ApiError> {
    let split = checked(&fields)?;
    let mut transaction = state.pool()?.begin().await?;
    known(&mut transaction, &split).await?;
    let was = view(&found(&mut transaction, id).await?);
    let is_changed = stock_splits::change(&mut transaction, id, &split)
        .await
        .map_err(|error| twice(error, &split))?;
    if !is_changed {
        return Err(ApiError::conflict(CONFIRMED));
    }
    let now = view(&found(&mut transaction, id).await?);
    let (action, detail) = ("stock_split_changed", changed(was, &now));
    record(&mut transaction, &state, &admin, action, (KIND, id), detail).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(Json(now))
}

pub async fn confirm(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
    Body(fields): Body<SeenFields>,
) -> Result<Json<Value>, ApiError> {
    let seen = seen_of(&fields)?;
    let mut transaction = state.pool()?.begin().await?;
    found(&mut transaction, id).await?;
    let by = (admin.user.id, state.clock.now());
    if !stock_splits::confirm(&mut transaction, id, seen, by).await? {
        let mut changed = ApiError::conflict(CHANGED);
        changed.details = vec![as_it_is(&found(&mut transaction, id).await?)];
        return Err(changed);
    }
    let row = view(&found(&mut transaction, id).await?);
    let (action, detail) = ("stock_split_confirmed", Some(row.clone()));
    record(&mut transaction, &state, &admin, action, (KIND, id), detail).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(Json(row))
}

pub async fn remove(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    let row = view(&found(&mut transaction, id).await?);
    if !stock_splits::remove(&mut transaction, id, state.clock.now()).await? {
        return Err(ApiError::not_found());
    }
    let action = "stock_split_removed";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        (KIND, id),
        Some(row),
    )
    .await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(StatusCode::NO_CONTENT)
}
