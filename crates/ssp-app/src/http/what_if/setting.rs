use crate::db::market_events::{self, DayEvent};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::replay::grid::MILLIS;
use crate::replay::whatif::installed::Desk;
use crate::replay::whatif::shelf::{Shelf, Shown};
use serde_json::{Value, json};
use ssp_core::whatif::events::{FEW_PAST_DAYS, is_told_by};
use ssp_core::whatif::form::{After, Key, Way};
use ssp_core::whatif::known::Known;
use ssp_core::whatif::picture::near_the_forward;
use ssp_core::whatif::rule::KeyDial;
use ssp_core::whatif::spot::MINUTE;
use time::Date;

const PAISE: f64 = 100.0;
const NO_MOVE: f64 = 0.0;
const HALF_AN_HOUR: u64 = 30 * MINUTE;
const DAY_KINDS: [(&str, &str); 3] = [
    ("budget", "budget_day"),
    ("policy", "rbi_day"),
    ("election", "election_day"),
];

fn paise(rupees: f64) -> i64 {
    (rupees * PAISE).round() as i64
}

fn strikes(known: &Known) -> Value {
    let prices = known.prices();
    let both = prices.calls.iter().zip(&prices.puts);
    let traded = prices.strikes.iter().zip(both);
    let traded = traded.filter(|(_, (call, put))| call.is_some() || put.is_some());
    let traded: Vec<i64> = traded.map(|(strike, _)| paise(*strike)).collect();
    let listed = prices.strikes.windows(2);
    let step = listed.map(|two| paise(two[1] - two[0])).min();
    json!({
        "at_the_money_paise": near_the_forward(known).map(paise),
        "step_paise": step,
        "lowest_traded_paise": traded.first(),
        "highest_traded_paise": traded.last(),
    })
}

fn rests_on(desk: &Desk, shown: &Shown) -> Value {
    let known = &shown.picture.known;
    let years = desk.installed.rule.years.iter();
    let mut year = years.filter(|held| held.year == known.date().year());
    let dials = year.next().map_or(&[][..], |held| &held.dials[..]);
    let group = shown.setting.start.behind.group(shown.picture.paths.from);
    let held = |way: Way| {
        let key = Key {
            after: After::Sixty,
            group,
            way,
        };
        dials.iter().find(|held| held.key == key)
    };
    let number = |name: &str, value: f64, range: Option<[f64; 2]>| {
        json!({
            "name": name,
            "value": value,
            "from": range.map(|range| range[0]),
            "to": range.map(|range| range[1]),
        })
    };
    let vix = known.evening().vix;
    let follows = |name: &str, dial: &KeyDial| {
        number(
            name,
            dial.dial.at(vix, NO_MOVE),
            dial.ranges.first().copied(),
        )
    };
    let [fall, rise] = Way::ALL.map(held);
    let numbers = [
        fall.map(|dial| follows("follows_a_fall", dial)),
        rise.map(|dial| follows("follows_a_rise", dial)),
        fall.map(|dial| number("with_the_clock", dial.time, dial.time_range)),
        fall.map(|dial| number("by_itself_an_hour", dial.drift, dial.drift_range)),
    ];
    json!({
        "days": fall.map(|dial| dial.days),
        "numbers": numbers.into_iter().flatten().collect::<Vec<Value>>(),
    })
}

fn past_days(shown: &Shown) -> Value {
    let (picture, open) = (&shown.picture, shown.picture.known.hours().open);
    let ts = |minute: usize| (open + minute as u64 * MINUTE) * MILLIS;
    let runs = picture.paths.runs.iter();
    let by_run = runs.clone().map(|drawn| {
        let different = drawn.different_days();
        json!({"from_ts": ts(drawn.run.from), "to_ts": ts(drawn.run.to), "days": drawn.days,
            "different": different.is_finite().then(|| different.round() as u64)})
    });
    json!({
        "alike": picture.alike,
        "by_run": by_run.collect::<Vec<Value>>(),
        "few": runs.clone().any(|drawn| drawn.days.min(drawn.smile_days) < FEW_PAST_DAYS),
    })
}

fn warnings(known: &Known, events: &[DayEvent], entered: bool) -> Vec<&'static str> {
    let day = known.day();
    let left = known.hours().close - known.second();
    let ending = match left {
        _ if day.days_left > 0 => None,
        left if left <= HALF_AN_HOUR => Some("last_half_hour_of_expiry"),
        left if left <= 2 * HALF_AN_HOUR => Some("last_hour_of_expiry"),
        _ => None,
    };
    let named = DAY_KINDS.into_iter();
    let named = named.filter(|(kind, _)| events.iter().any(|event| event.kind == *kind));
    std::iter::once("not_judged_yet")
        .chain(named.map(|(_, warning)| warning))
        .chain((!entered).then_some("events_not_entered"))
        .chain(ending)
        .collect()
}

pub(super) async fn answer(
    state: &AppState,
    desk: &Desk,
    shelf: &Shelf,
    shown: &Shown,
) -> Result<Value, ApiError> {
    let (setting, known) = (&shown.setting, &shown.picture.known);
    let (day, date): (_, Date) = (known.day(), known.date());
    let pool = state.pool()?;
    let underlying = desk.installed.ground.index().name();
    let mut events = market_events::of_day(pool, date, underlying).await?;
    events.retain(|event| is_told_by(known.minute(), &event.description));
    let entered = market_events::has_year(pool, date.year()).await?;
    let told: Vec<Value> = events
        .iter()
        .map(|event| {
            json!({"day": date.to_string(), "kind": event.kind, "words": event.description})
        })
        .collect();
    let added = shown.picture.added.as_ref();
    let added = added.and_then(|added| added.as_ref().ok());
    let is_a_day = setting
        .line
        .as_ref()
        .is_some_and(|line| line.day().is_some());
    let of_the_line = [
        (
            added.is_some_and(|added| added.is_pushed(shown.picture.paths.count)),
            "line_is_pushed",
        ),
        (is_a_day, "named_day"),
    ];
    let mut warnings = warnings(known, &events, entered);
    warnings.extend(
        of_the_line
            .iter()
            .filter(|(is_so, _)| *is_so)
            .map(|(_, name)| *name),
    );
    let first = shelf.first_second().unwrap_or(known.second());
    Ok(json!({
        "version": shown.version,
        "seed": setting.seed,
        "rule_version": desk.installed.rule.version,
        "line": setting.line,
        "line_reached_by_paths": added.and_then(|added| added.reached_by),
        "start_ts": first * MILLIS,
        "minute_ts": known.second() * MILLIS,
        "day": date.to_string(),
        "expiry": day.expiry.to_string(),
        "days_left": day.days_left,
        "closes_ts": known.hours().close * MILLIS,
        "vix_x100": known.india_vix().map(paise),
        "vix_group": null,
        "recorded_evening": setting.start.recorded_evening.map(|date| date.to_string()),
        "past_days": past_days(shown),
        "events": told,
        "strikes": strikes(known),
        "rests_on": rests_on(desk, shown),
        "warnings": warnings,
    }))
}
