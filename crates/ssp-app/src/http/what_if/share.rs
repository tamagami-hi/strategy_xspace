use super::line::MOVED;
use super::picture::in_steps;
use super::{desk_of, not_started};
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::replays::{refused, session_of};
use crate::replay::grid::MILLIS;
use crate::replay::whatif::installed::Desk;
use crate::replay::whatif::shares_held::SharesHeld;
use crate::replay::whatif::shelf::Shown;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::whatif::cloud::Edges;
use ssp_core::whatif::given::{HOUR, Reach, reach};
use ssp_core::whatif::mover::Mover;
use ssp_core::whatif::share_asked::{HourAsked, hour_asked};
use ssp_core::whatif::spot::MINUTE;
use time::Date;
use uuid::Uuid;

const NO_SHARES: &str = "no_shares";
const NONE_HELD: &str = "no prices of the shares are installed for this underlying";
const FURTHEST_PERCENT: f64 = 20.0;
const PERCENT: f64 = 100.0;
const A_PERCENT: &str = "a move in percent, not 0, up to 20 either way, with two decimals at most";
const BOTH: &str = "a share and its move together, or neither";
const ONE_OF_THEM: &str = "one of the shares that the answer names, or banks";

#[derive(Debug, Deserialize)]
pub struct ShareAsked {
    pub of: Option<String>,
    pub percent: Option<f64>,
    pub version: Option<u64>,
}

struct Asked<'a> {
    shown: &'a Shown,
    shares: &'a SharesHeld,
}

fn hundredths(value: f64) -> f64 {
    (value * PERCENT).round() / PERCENT
}

fn percent_of(moved: f64) -> f64 {
    moved.exp_m1() * PERCENT
}

fn is_a_move(percent: f64) -> bool {
    let is_whole = (hundredths(percent) - percent).abs() < 1e-9;
    percent != 0.0 && percent.abs() <= FURTHEST_PERCENT && is_whole
}

fn furthest_percent(reach: &Reach) -> f64 {
    (-percent_of(-reach.furthest) * PERCENT).floor() / PERCENT
}

fn lines(edges: &Edges, of: impl Fn(&[f32]) -> Value) -> Value {
    let [[p5, p95], [p25, p75]] = &edges.inner;
    json!({
        "p5": of(p5),
        "p25": of(p25),
        "p50": of(&edges.middle),
        "p75": of(p75),
        "p95": of(p95),
    })
}

impl Asked<'_> {
    fn from(&self) -> usize {
        self.shown.picture.paths.from
    }

    fn days_after(&self, until: Date) -> Option<usize> {
        let date = self.shown.picture.known.date();
        let trading = &self.shown.setting.start.trading;
        Some(trading.through(until, date)?.len().saturating_sub(2))
    }

    fn reach(&self, mover: &Mover) -> Result<Reach, &'static str> {
        if let Some(why) = self.shares.shuts(mover, self.from()) {
            return Err(why);
        }
        let (known, behind) = (&self.shown.picture.known, &self.shown.setting.start.behind);
        let learnt = self.shares.learnt((known.date(), behind), mover);
        let reach = reach((known, behind), self.from(), (mover, learnt.as_ref()));
        reach.map_err(|why| why.name())
    }

    fn hour(&self, mover: &Mover, percent: f64) -> Result<HourAsked, &'static str> {
        self.reach(mover)?;
        let picture = &self.shown.picture;
        let around = (picture.known.as_ref(), &self.shown.setting.start.behind);
        let learnt = self.shares.learnt((around.0.date(), around.1), mover);
        let moved = (percent / PERCENT).ln_1p();
        let asked = (mover, learnt.as_ref());
        hour_asked(around, &picture.paths, asked, moved).map_err(|why| why.name())
    }

    fn mover(&self, mover: &Mover) -> Value {
        let reach = self.reach(mover);
        let date = self.shown.picture.known.date();
        let (weight, until) = (mover.weight(date), mover.priced_until(date));
        let (reach, refused) = (reach.as_ref().ok(), reach.as_ref().err());
        json!({
            "of": mover.name,
            "weight_percent": weight.map(|weight| hundredths(weight * PERCENT)),
            "usual_hour_percent": reach.map(|reach| hundredths(percent_of(reach.usual))),
            "furthest_percent": reach.map(furthest_percent),
            "prices_until": until.map(|date| date.to_string()),
            "days_without_prices": until.and_then(|until| self.days_after(until)),
            "refused": refused,
        })
    }

    fn answer(&self, mover: &Mover, percent: f64) -> Value {
        let found = self.hour(mover, percent);
        let (hour, missing) = (found.as_ref().ok(), found.as_ref().err());
        let now = self.shown.picture.known.second();
        let level = |level: f32| level.is_finite().then(|| in_steps(f64::from(level)));
        let levels = hour.map(|hour| {
            let each = |line: &[f32]| json!(line.iter().map(|at| level(*at)).collect::<Vec<_>>());
            let mut levels = lines(&hour.levels, each);
            let minutes = (0..=HOUR as u64).map(|minute| (now + minute * MINUTE) * MILLIS);
            levels["minutes"] = json!(minutes.collect::<Vec<u64>>());
            levels
        });
        let after = |line: &[f32]| json!(line.first().and_then(|at| level(*at)));
        json!({
            "of": mover.name,
            "percent": percent,
            "usual_hours": hour.map(|hour| hundredths(hour.usual_hours)),
            "alone_percent": hour.map(|hour| hundredths(percent_of(hour.own_weight))),
            "paths": hour.map(|hour| hour.paths),
            "of_paths": self.shown.picture.paths.count,
            "missing": missing,
            "levels": levels,
            "without": hour.map(|hour| lines(&hour.without, after)),
        })
    }
}

fn told(desk: &Desk, shown: &Shown, wanted: Option<(String, f64)>) -> Result<Value, ApiError> {
    let shares = desk.installed.shares.as_ref();
    let shares = shares.ok_or_else(|| not_started(NO_SHARES, NONE_HELD))?;
    let asked = Asked { shown, shares };
    let now = shown.picture.known.second();
    let movers = shares.on(shown.picture.known.date());
    let answer = match wanted {
        None => None,
        Some((of, percent)) => {
            let mover = movers.iter().find(|mover| mover.name == of);
            let mover = mover.ok_or_else(|| refused("of", ONE_OF_THEM))?;
            Some(asked.answer(mover, percent))
        }
    };
    let movers = movers.iter().map(|mover| asked.mover(mover));
    Ok(json!({
        "version": shown.version,
        "minute_ts": now * MILLIS,
        "ends_ts": (now + HOUR as u64 * MINUTE) * MILLIS,
        "movers": movers.collect::<Vec<Value>>(),
        "asked": answer,
    }))
}

pub async fn share(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<ShareAsked>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    let wanted = match (asked.of, asked.percent) {
        (None, None) => None,
        (Some(of), Some(percent)) if is_a_move(percent) => Some((of, percent)),
        (Some(_), Some(_)) => return Err(refused("percent", A_PERCENT)),
        _ => return Err(refused("of", BOTH)),
    };
    let shown = handle.shelf().shown().ok_or_else(ApiError::not_found)?;
    if asked
        .version
        .is_some_and(|version| version != shown.version)
    {
        return Err(ApiError::what_if_moved(MOVED));
    }
    let desk = desk_of(&state, &handle.watched).await?;
    let read = tokio::task::spawn_blocking(move || told(&desk, &shown, wanted));
    read.await.map_err(ApiError::internal)?.map(Json)
}
