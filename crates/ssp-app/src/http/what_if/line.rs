use super::desk_of;
use super::picture::ADDED;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::replays::{refused, session_of};
use crate::replay::grid::MILLIS;
use crate::replay::whatif::engine::{Picture, contract_of, pricer};
use crate::replay::whatif::installed::{Desk, Installed};
use crate::replay::whatif::shelf::Shown;
use serde::Deserialize;
use ssp_core::archive::chain::columns::Side;
use ssp_core::whatif::known::{Known, NotKnown};
use ssp_core::whatif::paths::Paths;
use ssp_core::whatif::picture::{LINES, at_the_money};
use ssp_core::whatif::price::{Contract, Pricer, shown_paise};
use ssp_core::whatif::spot::MINUTE;
use ssp_core::whatif::stood::Stood;
use ssp_core::whatif::why::{Parts, on_a_line};
use std::sync::Arc;
use uuid::Uuid;

const ONE_OF_LINES: &str = "lower, normal, upper, or added when a line is";
const ONE_OF_CONTRACTS: &str =
    "atm_straddle, or ce: or pe: with a strike of the day's chain in paise";
const A_MINUTE_OF_IT: &str = "a minute of the picture";
const MOVED: &str = "a newer picture has been drawn: read it again";
const NOT_PRICED: &str = "the picture has no prices";
const PAISE: f64 = 100.0;
const STRADDLE: &str = "atm_straddle";

#[derive(Debug, Deserialize)]
pub struct PlaceAsked {
    pub line: String,
    pub ts: u64,
    pub version: Option<u64>,
}

pub(super) struct Drawn {
    pub desk: Arc<Desk>,
    pub shown: Shown,
    pub line: usize,
    pub minute: usize,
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
    pub line: usize,
    pub minute: usize,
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
    let line = line.ok_or_else(|| refused("line", ONE_OF_LINES))?;
    if asked
        .version
        .is_some_and(|version| version != shown.version)
    {
        return Err(ApiError::what_if_moved(MOVED));
    }
    let since = asked.ts.checked_sub(shown.picture.known.second() * MILLIS);
    let since = since.filter(|since| since.is_multiple_of(MINUTE * MILLIS));
    let minute = since.map(|since| (since / (MINUTE * MILLIS)) as usize);
    let minute = minute.filter(|minute| *minute < shown.picture.paths.minutes());
    Ok(Drawn {
        desk: desk_of(state, &handle.watched).await?,
        line,
        minute: minute.ok_or_else(|| refused("ts", A_MINUTE_OF_IT))?,
        shown,
    })
}

impl Drawn {
    pub async fn read<T: Send + 'static>(
        self,
        answer: impl FnOnce(&Read<'_>) -> Result<T, ApiError> + Send + 'static,
    ) -> Result<T, ApiError> {
        let read = tokio::task::spawn_blocking(move || {
            let (shown, picture) = (&self.shown, self.shown.picture.as_ref());
            let (known, installed) = (picture.known.as_ref(), self.desk.installed.as_ref());
            let priced = |paths| {
                let pricer = pricer(installed, &shown.setting, (known, paths));
                pricer.map_err(|why: NotKnown| super::not_started(why.name(), NOT_PRICED))
            };
            let added = picture.added.as_ref().and_then(|added| added.as_ref().ok());
            let added = added.map(|added| &added.line);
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
                minute: self.minute,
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

impl<'a> Read<'a> {
    pub fn on(&self) -> &Line<'a> {
        &self.lines[self.line]
    }

    pub fn ts(&self) -> u64 {
        (self.known.second() + self.minute as u64 * MINUTE) * MILLIS
    }

    pub fn legs(&self, name: &str) -> Result<Vec<Contract>, ApiError> {
        let not_one = || refused("contract", ONE_OF_CONTRACTS);
        if name == STRADDLE {
            let strike = at_the_money(self.known).ok_or_else(not_one)?;
            let of = |side| Contract { side, strike };
            return Ok([Side::Call, Side::Put].map(of).to_vec());
        }
        let (side, strike) = name.split_once(':').ok_or_else(not_one)?;
        let side = match side {
            "ce" => Side::Call,
            "pe" => Side::Put,
            _ => return Err(not_one()),
        };
        let contract = contract_of(side, strike.parse().map_err(|_| not_one())?);
        let is_listed = self.known.prices().lists(contract.strike);
        is_listed.then(|| vec![contract]).ok_or_else(not_one)
    }
}
