use super::desk_of;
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
use ssp_core::whatif::picture::{LINES, at_the_money};
use ssp_core::whatif::price::{Contract, Pricer, shown_paise};
use ssp_core::whatif::spot::MINUTE;
use std::sync::Arc;
use uuid::Uuid;

const ONE_OF_LINES: &str = "lower, normal or upper";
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

pub(super) struct Read<'a> {
    pub installed: &'a Installed,
    pub shown: &'a Shown,
    pub picture: &'a Picture,
    pub known: &'a Known,
    pub pricer: Pricer<'a>,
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
    let named = |name: &&str| *name == asked.line;
    let line = LINES.iter().position(named);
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
            let picture = self.shown.picture.as_ref();
            let pricer = pricer(&self.desk.installed, &self.shown.setting, picture);
            let not_priced = |why: NotKnown| super::not_started(why.name(), NOT_PRICED);
            answer(&Read {
                installed: &self.desk.installed,
                shown: &self.shown,
                picture,
                known: &picture.known,
                pricer: pricer.map_err(not_priced)?,
                line: self.line,
                minute: self.minute,
            })
        });
        read.await.map_err(ApiError::internal)?
    }
}

impl Read<'_> {
    pub fn path(&self) -> usize {
        self.picture.lines[self.line]
    }

    pub fn ts(&self) -> u64 {
        (self.known.second() + self.minute as u64 * MINUTE) * MILLIS
    }

    pub fn price(&self, legs: &[Contract], (path, minute): (usize, usize)) -> Option<f64> {
        let at = [self.pricer.path_at(path, minute)];
        let each = legs
            .iter()
            .map(|leg| self.pricer.each(*leg, minute, &at)[0]);
        Some(each.sum::<f64>()).filter(|price| !price.is_nan())
    }

    pub fn shown_price(&self, legs: &[Contract], at: (usize, usize)) -> Option<i64> {
        self.price(legs, at).map(shown_paise)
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
