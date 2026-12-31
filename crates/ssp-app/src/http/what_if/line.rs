use super::desk_of;
use super::picture::ADDED;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::replays::{answered, refused, session_of};
use crate::replay::Handle;
use crate::replay::grid::MILLIS;
use crate::replay::whatif::engine::{Picture, contract_of, pricer, rule_of};
use crate::replay::whatif::installed::{Desk, Installed};
use crate::replay::whatif::shelf::Shown;
use crate::replay::whatif::{Real, RealAsked, There, first_start};
use serde::Deserialize;
use ssp_core::archive::chain::columns::Side;
use ssp_core::whatif::known::{Known, NotKnown};
use ssp_core::whatif::paths::Paths;
use ssp_core::whatif::picture::{LINES, near_the_forward};
use ssp_core::whatif::price::{Contract, Pricer, shown_paise};
use ssp_core::whatif::rule::InYear;
use ssp_core::whatif::spot::MINUTE;
use ssp_core::whatif::steps::Steps;
use ssp_core::whatif::stood::Stood;
use ssp_core::whatif::why::{Parts, on_a_line};
use std::sync::Arc;
use uuid::Uuid;

const ONE_OF_LINES: &str = "lower, normal, upper, real, or added when a line is";
const ONE_OF_CONTRACTS: &str =
    "atm_straddle, or ce:, pe: or straddle: with a strike of the day's chain in paise";
const A_MINUTE_OF_IT: &str =
    "a minute of the picture, or on the real line of the chain one that has passed since 09:20";
pub(super) const REAL: &str = "real";
pub(super) const MOVED: &str = "a newer picture has been drawn: read it again";
const NOT_PRICED: &str = "the picture has no prices";
const PAISE: f64 = 100.0;
const STRADDLE: &str = "atm_straddle";
const BOTH: [Side; 2] = [Side::Call, Side::Put];

#[derive(Debug, Deserialize)]
pub struct PlaceAsked {
    pub line: String,
    pub ts: u64,
    pub version: Option<u64>,
}

pub(super) struct Drawn {
    pub desk: Arc<Desk>,
    pub shown: Shown,
    pub line: Option<usize>,
    pub minute: usize,
    second: u64,
    handle: Arc<Handle>,
}

pub(super) enum On<'a> {
    Line(&'a Line<'a>),
    Real(&'a There),
}

pub(super) struct Line<'a> {
    pub name: &'static str,
    pub path: usize,
    pub paths: &'a Paths,
    pub pricer: &'a Pricer<'a>,
}

pub(super) struct Read<'a> {
    pub installed: &'a Installed,
    pub shown: &'a Shown,
    pub picture: &'a Picture,
    pub known: &'a Known,
    pub lines: Vec<Line<'a>>,
    pub line: Option<usize>,
    pub real: &'a Real,
    pub rule: InYear<'a>,
    pub minute: usize,
    second: u64,
}

pub(super) fn to_paise(rupees: f64) -> i64 {
    (rupees * PAISE).round() as i64
}

pub(super) async fn drawn(
    state: &AppState,
    signed: &SignedIn,
    (id, asked): (Uuid, &PlaceAsked),
) -> Result<Drawn, ApiError> {
    let handle = session_of(state, signed, id)?;
    handle.touch(state.clock.now());
    let shown = handle.shelf().shown().ok_or_else(ApiError::not_found)?;
    let has_one = matches!(shown.picture.added, Some(Ok(_)));
    let mut names = LINES.iter().chain(has_one.then_some(&ADDED));
    let line = names.position(|name| *name == asked.line);
    if line.is_none() && asked.line != REAL {
        return Err(refused("line", ONE_OF_LINES));
    }
    if asked
        .version
        .is_some_and(|version| version != shown.version)
    {
        return Err(ApiError::what_if_moved(MOVED));
    }
    let known = shown.picture.known.as_ref();
    let not_one = || refused("ts", A_MINUTE_OF_IT);
    let whole = asked.ts.is_multiple_of(MILLIS).then_some(asked.ts / MILLIS);
    let second = whole.ok_or_else(not_one)?;
    let (now, first) = (known.second(), first_start(known.hours()));
    let is_whole = second.abs_diff(now).is_multiple_of(MINUTE);
    let has_passed = line.is_none() && (first..now).contains(&second);
    let minute = (second.saturating_sub(now) / MINUTE) as usize;
    let is_ahead = second >= now && minute < shown.picture.paths.minutes();
    if !(is_whole && (has_passed || is_ahead)) {
        return Err(not_one());
    }
    Ok(Drawn {
        desk: desk_of(state, &handle.watched).await?,
        line,
        minute,
        second,
        shown,
        handle,
    })
}

impl Drawn {
    pub fn since_the_picture(self) -> Result<Self, ApiError> {
        match self.second < self.shown.picture.known.second() {
            true => Err(refused("ts", A_MINUTE_OF_IT)),
            false => Ok(self),
        }
    }

    pub async fn read<T: Send + 'static>(
        self,
        legs: Vec<Contract>,
        answer: impl FnOnce(&Read<'_>) -> Result<T, ApiError> + Send + 'static,
    ) -> Result<T, ApiError> {
        let asked = RealAsked {
            desk: Arc::clone(&self.desk),
            shown: self.shown.clone(),
            second: self.second,
            legs,
        };
        let real = self.handle.real(asked).await.map_err(answered)?;
        let real = real.ok_or_else(|| ApiError::what_if_moved(MOVED))?;
        let read = tokio::task::spawn_blocking(move || {
            let (shown, picture) = (&self.shown, self.shown.picture.as_ref());
            let (known, installed) = (picture.known.as_ref(), self.desk.installed.as_ref());
            let priced = |paths| {
                let pricer = pricer(installed, &shown.setting, (known, paths));
                pricer.map_err(|why: NotKnown| super::not_started(why.name(), NOT_PRICED))
            };
            let added = picture.added.as_ref().and_then(|added| added.as_ref().ok());
            let added = added.map(|added| &added.line);
            let rule = rule_of(installed, known);
            let rule = rule.map_err(|why| super::not_started(why.name(), NOT_PRICED))?;
            let pricer = priced(&picture.paths)?;
            let of_the_added = added.map(priced).transpose()?;
            let drawn = LINES.iter().zip(picture.lines).map(|(name, path)| Line {
                name,
                path,
                paths: &picture.paths,
                pricer: &pricer,
            });
            let added = added
                .zip(of_the_added.as_ref())
                .map(|(paths, pricer)| Line {
                    name: ADDED,
                    path: 0,
                    paths,
                    pricer,
                });
            answer(&Read {
                lines: drawn.chain(added).collect(),
                line: self.line,
                real: &real,
                rule,
                minute: self.minute,
                second: self.second,
                installed,
                shown,
                picture,
                known,
            })
        });
        read.await.map_err(ApiError::internal)?
    }
}

impl Line<'_> {
    pub fn price(&self, legs: &[Contract], minute: usize) -> Option<i64> {
        let at = [self.pricer.path_at(self.path, minute)];
        let each = legs
            .iter()
            .map(|leg| self.pricer.each(*leg, minute, &at)[0]);
        let price = Some(each.sum::<f64>()).filter(|price| !price.is_nan());
        price.map(shown_paise)
    }

    pub fn stood(&self, contract: Contract, minute: usize) -> Option<Stood> {
        Stood::on_a_line(self.pricer, contract, (self.path, minute))
    }

    pub fn why(&self, legs: &[Contract], minute: usize) -> Vec<Option<Parts>> {
        on_a_line(self.pricer, legs, (self.path, minute))
    }
}

impl On<'_> {
    pub fn spot(&self, minute: usize) -> Option<f64> {
        match self {
            Self::Line(line) => {
                let spot = line.pricer.path_at(line.path, minute).spot;
                Some(spot).filter(|spot| !spot.is_nan())
            }
            Self::Real(there) => Some(there.known.moment().index),
        }
    }
}

pub(super) fn traded(known: &Known, legs: &[Contract]) -> Option<i64> {
    let prices = legs
        .iter()
        .map(|leg| known.prices().price(leg.side, leg.strike));
    prices.sum::<Option<f64>>().map(to_paise)
}

impl<'a> Read<'a> {
    pub fn steps(&'a self, known: &'a Known) -> Steps<'a> {
        Steps {
            known,
            behind: &self.shown.setting.start.behind,
            dialled: &self.rule,
        }
    }

    pub fn on(&'a self) -> Result<On<'a>, &'static str> {
        match self.line {
            Some(line) => Ok(On::Line(&self.lines[line])),
            None => self.real.there.as_ref().map(On::Real).map_err(|why| *why),
        }
    }

    pub fn line_name(&self) -> &'static str {
        self.line.map_or(REAL, |line| self.lines[line].name)
    }

    pub fn ts(&self) -> u64 {
        self.second * MILLIS
    }
}

pub(super) fn legs_of(known: &Known, name: &str) -> Result<Vec<Contract>, ApiError> {
    let not_one = || refused("contract", ONE_OF_CONTRACTS);
    if name == STRADDLE {
        let strike = near_the_forward(known).ok_or_else(not_one)?;
        let of = |side| Contract { side, strike };
        return Ok(BOTH.map(of).to_vec());
    }
    let (side, strike) = name.split_once(':').ok_or_else(not_one)?;
    let sides: &[Side] = match side {
        "ce" => &[Side::Call],
        "pe" => &[Side::Put],
        "straddle" => &BOTH,
        _ => return Err(not_one()),
    };
    let strike = strike.parse().map_err(|_| not_one())?;
    let legs = sides.iter().map(|side| contract_of(*side, strike));
    let is_listed = |leg: &Contract| known.prices().lists(leg.strike);
    let legs: Vec<Contract> = legs.filter(is_listed).collect();
    (!legs.is_empty()).then_some(legs).ok_or_else(not_one)
}
