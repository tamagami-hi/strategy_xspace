pub mod added;
pub mod drawer;
pub mod engine;
pub mod installed;
mod kept;
pub mod money;
pub mod onward;
pub mod setting;
pub mod shares_held;
pub mod shelf;
pub mod side;

use crate::replay::whatif::drawer::Drawer;
use crate::replay::whatif::installed::Desk;
use crate::replay::whatif::shelf::{Asked, Shelf, Shown};
use crate::replay::{Command, ControlError, Handle};
use ssp_core::archive::chain::header::IST;
use ssp_core::whatif::highest::Seen;
use ssp_core::whatif::judge::FIRST_START;
use ssp_core::whatif::known::{Known, NotKnown};
use ssp_core::whatif::peak::Peak;
use ssp_core::whatif::price::Contract;
use ssp_core::whatif::spot::Hours;
use ssp_core::whatif::why::Parts;
use std::sync::Arc;
use time::OffsetDateTime;
use time::macros::format_description;
use tokio::sync::oneshot;

const FOLLOWS: &str =
    "a what-if is kept only on a replay with no strategy, and this replay follows one";
const HAS_ORDERS: &str = "a what-if is kept only on a replay with no orders";
const NO_MINUTE_YET: &str = "no minute of the day has ended yet";
const NONE_LEFT: &str = "no minute of the day is left to draw";

pub enum WhatIfAsked {
    Set { asked: Asked, drawer: Arc<Drawer> },
    Drop,
}

pub struct RealAsked {
    pub desk: Arc<Desk>,
    pub shown: Shown,
    pub legs: Vec<Contract>,
    pub second: u64,
}

pub struct There {
    pub known: Known,
    pub why: Vec<Option<Parts>>,
}

pub struct Real {
    pub peak: Result<Peak, &'static str>,
    pub seen: Seen,
    pub there: Result<There, &'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSet {
    FollowsAStrategy,
    HasOrders,
    NoMinuteYet,
    TooEarly(u64),
    TooLate,
    NotKnown(NotKnown),
}

impl Handle {
    pub fn shelf(&self) -> &Arc<Shelf> {
        &self.what_if
    }

    pub async fn what_if(&self, asked: WhatIfAsked) -> Result<Result<u64, NotSet>, ControlError> {
        let (reply, answer) = oneshot::channel();
        let sent = self.commands.send(Command::WhatIf(asked, reply));
        sent.map_err(|_| ControlError::Closed)?;
        answer.await.map_err(|_| ControlError::Closed)
    }
}

impl Handle {
    pub async fn real(&self, asked: RealAsked) -> Result<Option<Real>, ControlError> {
        let (reply, answer) = oneshot::channel();
        let sent = self.commands.send(Command::Real(asked, reply));
        sent.map_err(|_| ControlError::Closed)?;
        answer.await.map_err(|_| ControlError::Closed)
    }
}

pub fn first_start(hours: Hours) -> u64 {
    hours.open + FIRST_START
}

fn minute_words(second: u64) -> String {
    let at = i64::try_from(second).ok();
    let at = at.and_then(|at| OffsetDateTime::from_unix_timestamp(at).ok());
    let words = at.and_then(|at| {
        let form = format_description!("[hour]:[minute]");
        at.to_offset(IST).format(form).ok()
    });
    words.unwrap_or_else(|| second.to_string())
}

impl NotSet {
    pub fn without_a_minute(hours: Hours, second: u64) -> Self {
        match first_start(hours) {
            first if second < first => Self::TooEarly(first),
            _ => Self::NoMinuteYet,
        }
    }

    pub fn is_a_conflict(self) -> bool {
        matches!(self, Self::FollowsAStrategy | Self::HasOrders)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::FollowsAStrategy => "strategy_attached",
            Self::HasOrders => "has_orders",
            Self::NoMinuteYet => NotKnown::NoMinute.name(),
            Self::TooEarly(_) => "too_early",
            Self::TooLate => "too_late",
            Self::NotKnown(why) => why.name(),
        }
    }

    pub fn words(self) -> String {
        match self {
            Self::FollowsAStrategy => FOLLOWS.to_string(),
            Self::HasOrders => HAS_ORDERS.to_string(),
            Self::NoMinuteYet => NO_MINUTE_YET.to_string(),
            Self::TooEarly(first) => format!(
                "the first start of the day is {}: no option prices of past days are kept before it",
                minute_words(first)
            ),
            Self::TooLate => NONE_LEFT.to_string(),
            Self::NotKnown(why) => why.to_string(),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/support/expiry_afternoon.rs"]
pub(crate) mod expiry_afternoon;

#[cfg(test)]
#[path = "../../../../tests/support/whatif_days.rs"]
pub(crate) mod whatif_days;

#[cfg(test)]
#[path = "../../../../tests/support/whatif_files.rs"]
pub(crate) mod whatif_files;

#[cfg(test)]
#[path = "../../../../tests/support/whatif_shares.rs"]
mod whatif_shares;

#[cfg(test)]
#[path = "../../../../tests/support/whatif_world.rs"]
pub(crate) mod whatif_world;

#[cfg(test)]
#[path = "../../../../tests/support/live_world.rs"]
pub(crate) mod live_world;

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/whatif/session.rs"]
mod session;
