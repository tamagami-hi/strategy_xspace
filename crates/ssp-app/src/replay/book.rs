use ssp_core::archive::chain::columns::Side as ChainSide;
use ssp_core::costs::lots::Lot;
use ssp_core::instrument::InstrumentKey;
use ssp_core::results::fills::Side;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contract {
    Option { side: ChainSide, strike_paise: i64 },
    Future,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instrument {
    pub expiry: Date,
    pub contract: Contract,
}

impl Instrument {
    pub fn kind(&self) -> &'static str {
        match self.contract {
            Contract::Option {
                side: ChainSide::Call,
                ..
            } => "CE",
            Contract::Option {
                side: ChainSide::Put,
                ..
            } => "PE",
            Contract::Future => "FUT",
        }
    }

    pub fn strike_paise(&self) -> Option<i64> {
        match self.contract {
            Contract::Option { strike_paise, .. } => Some(strike_paise),
            Contract::Future => None,
        }
    }
}

pub fn side_name(side: Side) -> &'static str {
    match side {
        Side::Buy => "buy",
        Side::Sell => "sell",
    }
}

pub fn side_named(name: &str) -> Option<Side> {
    match name {
        "buy" => Some(Side::Buy),
        "sell" => Some(Side::Sell),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitReason {
    Manual,
    Stop,
    Target,
    Trail,
}

impl ExitReason {
    pub fn name(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Stop => "stop",
            Self::Target => "target",
            Self::Trail => "trail",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exit {
    pub second: u64,
    pub lots: i64,
    pub price_paise: i64,
    pub reason: ExitReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadeBy {
    pub root: u16,
    pub reentry: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leg {
    pub id: u16,
    pub instrument: Instrument,
    pub key: InstrumentKey,
    pub side: Side,
    pub lots: i64,
    pub lot: Lot,
    pub entry_paise: i64,
    pub entry_second: u64,
    pub exits: Vec<Exit>,
    pub made_by: Option<MadeBy>,
}

impl Leg {
    pub fn open_lots(&self) -> i64 {
        self.lots - self.exits.iter().map(|exit| exit.lots).sum::<i64>()
    }

    pub fn quantity(&self, lots: i64) -> i64 {
        lots * i64::from(self.lot.size)
    }

    pub fn pnl_at(&self, price_paise: i64, lots: i64) -> Option<i64> {
        let moved = i128::from(price_paise) - i128::from(self.entry_paise);
        let units = i128::from(self.quantity(lots)) * i128::from(self.side.sign());
        i64::try_from(moved * units).ok()
    }

    pub fn realised(&self) -> Option<i64> {
        self.exits.iter().try_fold(0_i64, |sum, exit| {
            sum.checked_add(self.pnl_at(exit.price_paise, exit.lots)?)
        })
    }

    pub fn mtm(&self, price_paise: Option<i64>) -> Option<i64> {
        match self.open_lots() {
            0 => Some(0),
            open => self.pnl_at(price_paise?, open),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    pub instrument: Instrument,
    pub key: InstrumentKey,
    pub side: Side,
    pub lots: i64,
    pub lot: Lot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closed {
    pub leg: u16,
    pub lots: i64,
    pub realised_paise: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub closed: Vec<Closed>,
    pub opened: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookFull;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotPlaced {
    Full,
    ClosedLater { leg: u16, exit_second: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotUndone {
    NoLeg,
    Exited { exit_second: u64 },
    MadeByRules { root: u16 },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ManualBook {
    legs: Vec<Leg>,
    issued: u16,
}

fn sum_of(each: impl Iterator<Item = Option<i64>>) -> Option<i64> {
    each.into_iter()
        .try_fold(0_i64, |sum, one| sum.checked_add(one?))
}

impl ManualBook {
    pub fn replaced(legs: Vec<Leg>) -> Result<Self, BookFull> {
        if legs.len() > usize::from(u16::MAX) {
            return Err(BookFull);
        }
        let numbered = legs.into_iter().zip(1..=u16::MAX);
        let legs: Vec<Leg> = numbered.map(|(leg, id)| Leg { id, ..leg }).collect();
        let issued = legs.last().map_or(0, |leg| leg.id);
        Ok(Self { legs, issued })
    }

    pub fn legs(&self) -> &[Leg] {
        &self.legs
    }

    fn next_id(&self) -> Option<u16> {
        self.issued.checked_add(1)
    }

    pub fn as_of(&self, second: u64) -> Self {
        let placed = self.legs.iter().filter(|leg| leg.entry_second <= second);
        let legs = placed.map(|leg| Leg {
            exits: leg
                .exits
                .iter()
                .filter(|exit| exit.second <= second)
                .copied()
                .collect(),
            ..leg.clone()
        });
        Self {
            legs: legs.collect(),
            issued: self.issued,
        }
    }

    fn closed_later(&self, order: &Order, second: u64) -> Option<NotPlaced> {
        self.legs.iter().find_map(|leg| {
            let opposite = leg.instrument == order.instrument
                && leg.side != order.side
                && leg.entry_second <= second;
            let later = leg.exits.iter().map(|exit| exit.second);
            let exit_second = later.filter(|at| *at > second).min()?;
            opposite.then_some(NotPlaced::ClosedLater {
                leg: leg.id,
                exit_second,
            })
        })
    }

    fn closing(&self, order: &Order, second: u64) -> Vec<(usize, i64)> {
        let mut left = order.lots;
        let mut closing = Vec::new();
        for (at, leg) in self.legs.iter().enumerate() {
            let opposite = leg.instrument == order.instrument
                && leg.side != order.side
                && leg.entry_second <= second;
            let lots = leg.open_lots().min(left);
            if opposite && lots > 0 {
                closing.push((at, lots));
                left -= lots;
            }
        }
        closing
    }

    pub fn place(&mut self, order: &Order, second: u64, price: i64) -> Result<Placed, NotPlaced> {
        if let Some(refused) = self.closed_later(order, second) {
            return Err(refused);
        }
        let closing = self.closing(order, second);
        let left = order.lots - closing.iter().map(|(_, lots)| lots).sum::<i64>();
        let opened = match left > 0 {
            true => Some(self.next_id().ok_or(NotPlaced::Full)?),
            false => None,
        };
        let exit = |lots| Exit {
            second,
            lots,
            price_paise: price,
            reason: ExitReason::Manual,
        };
        let closed = closing
            .into_iter()
            .map(|(at, lots)| {
                let leg = &mut self.legs[at];
                leg.exits.push(exit(lots));
                Closed {
                    leg: leg.id,
                    lots,
                    realised_paise: leg.pnl_at(price, lots),
                }
            })
            .collect();
        if let Some(id) = opened {
            self.issued = id;
            self.legs.push(Leg {
                id,
                instrument: order.instrument,
                key: order.key,
                side: order.side,
                lots: left,
                lot: order.lot,
                entry_paise: price,
                entry_second: second,
                exits: Vec::new(),
                made_by: None,
            });
        }
        Ok(Placed { closed, opened })
    }

    pub fn undo(&mut self, id: u16, second: u64) -> Result<Leg, NotUndone> {
        let placed = |leg: &Leg| leg.id == id && leg.entry_second <= second;
        let at = self.legs.iter().position(placed).ok_or(NotUndone::NoLeg)?;
        if let Some(made_by) = self.legs[at].made_by {
            return Err(NotUndone::MadeByRules { root: made_by.root });
        }
        let manual = self.legs[at]
            .exits
            .iter()
            .filter(|exit| exit.reason == ExitReason::Manual);
        match manual.map(|exit| exit.second).min() {
            Some(exit_second) => Err(NotUndone::Exited { exit_second }),
            None => {
                self.legs
                    .retain(|leg| leg.made_by.is_none_or(|made_by| made_by.root != id));
                let at = self.legs.iter().position(|leg| leg.id == id);
                at.map(|at| self.legs.remove(at)).ok_or(NotUndone::NoLeg)
            }
        }
    }

    pub fn realised(&self) -> Option<i64> {
        sum_of(self.legs.iter().map(Leg::realised))
    }

    pub fn unrealised(&self, price_of: impl Fn(&Instrument) -> Option<i64>) -> Option<i64> {
        sum_of(
            self.legs
                .iter()
                .map(|leg| leg.mtm(price_of(&leg.instrument))),
        )
    }

    pub fn total(&self, price_of: impl Fn(&Instrument) -> Option<i64>) -> Option<i64> {
        self.realised()?.checked_add(self.unrealised(price_of)?)
    }
}

mod rules;

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/book.rs"]
mod tests;
