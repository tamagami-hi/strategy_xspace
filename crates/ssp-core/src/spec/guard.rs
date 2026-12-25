use super::document::{Action, LegLevel, LegRisk};
use super::levels::{
    Bound, delta_reached, entry_level, favourable, locked, reached, scaled_level, spot_action,
    tighter, trailed, underlying_level,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub premium: i64,
    pub spot: Option<i64>,
    pub delta: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Beside {
    pub spot: Option<i64>,
    pub delta: Option<f64>,
}

impl Beside {
    pub fn with(self, premium: i64) -> Reading {
        Reading {
            premium,
            spot: self.spot,
            delta: self.delta,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entered {
    pub fill: u32,
    pub action: Action,
    pub premium: i64,
    pub spot: Option<i64>,
    pub bullish: bool,
}

#[derive(Debug, Clone, Default)]
struct SpotStop {
    initial: Option<i128>,
    stop: Option<i128>,
    best: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Guard {
    entered: Option<Entered>,
    initial: Option<i128>,
    stop: Option<i128>,
    best: i64,
    judged: Option<i64>,
    spot: SpotStop,
    delta_stop: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Breach {
    Stop { moved: bool, level: Option<i128> },
    Target { level: Option<i128> },
}

impl Guard {
    pub fn follow(&mut self, entered: Entered, risk: &LegRisk) {
        if self.fill() == Some(entered.fill) {
            return;
        }
        let stop_loss = risk.stop_loss.as_ref();
        let initial = stop_loss
            .and_then(|level| scaled_level(level, Bound::Stop, entered.action, entered.premium));
        let spot_initial = stop_loss
            .zip(entered.spot)
            .and_then(|(level, spot)| underlying_level(level, Bound::Stop, entered.bullish, spot));
        *self = Self {
            entered: Some(entered),
            initial,
            stop: initial,
            best: 0,
            judged: None,
            spot: SpotStop {
                initial: spot_initial,
                stop: spot_initial,
                best: 0,
            },
            delta_stop: stop_loss.is_some_and(LegLevel::on_delta),
        };
    }

    fn fill(&self) -> Option<u32> {
        self.entered.map(|entered| entered.fill)
    }

    pub fn judge(&mut self, risk: &LegRisk, reading: Reading, trailing: bool) -> Option<Breach> {
        let entered = self.entered?;
        let (action, price) = (entered.action, reading.premium);
        self.judged = Some(price);
        if let Some(stop) = self
            .stop
            .filter(|stop| reached(*stop, Bound::Stop, action, price))
        {
            let moved = self.stop != self.initial;
            let level = Some(stop);
            return Some(Breach::Stop { moved, level });
        }
        if let Some(found) = self.other_stop(risk, entered, reading) {
            return Some(found);
        }
        if let Some(found) = target(risk, entered, reading) {
            return Some(found);
        }
        self.best = self.best.max(favourable(action, entered.premium, price));
        self.follow_spot(entered, reading.spot);
        if trailing {
            self.trail(risk, entered);
        }
        None
    }

    pub fn judge_unpriced(
        &mut self,
        risk: &LegRisk,
        spot: Option<i64>,
        trailing: bool,
    ) -> Option<Breach> {
        let entered = self.entered?;
        let target = || {
            let level = risk.target.as_ref()?;
            spot_target(level, entered, spot).then_some(Breach::Target { level: None })
        };
        if let Some(found) = self.spot_stop(entered, spot).or_else(target) {
            return Some(found);
        }
        self.follow_spot(entered, spot);
        if trailing {
            self.trail_spot(risk, entered);
        }
        None
    }

    fn follow_spot(&mut self, entered: Entered, spot: Option<i64>) {
        if let Some((from, spot)) = entered.spot.zip(spot) {
            let moved = favourable(spot_action(entered.bullish), from, spot);
            self.spot.best = self.spot.best.max(moved);
        }
    }

    fn spot_stop(&self, entered: Entered, spot: Option<i64>) -> Option<Breach> {
        let (stop, spot) = self.spot.stop.zip(spot)?;
        let action = spot_action(entered.bullish);
        let moved = self.spot.stop != self.spot.initial;
        reached(stop, Bound::Stop, action, spot).then_some(Breach::Stop { moved, level: None })
    }

    fn other_stop(&self, risk: &LegRisk, entered: Entered, reading: Reading) -> Option<Breach> {
        if let Some(found) = self.spot_stop(entered, reading.spot) {
            return Some(found);
        }
        let stop_loss = risk.stop_loss.as_ref();
        let delta_hit = stop_loss
            .zip(reading.delta)
            .is_some_and(|(level, delta)| delta_reached(level, Bound::Stop, entered.action, delta));
        delta_hit.then_some(Breach::Stop {
            moved: false,
            level: None,
        })
    }

    fn trail(&mut self, risk: &LegRisk, entered: Entered) {
        let (action, entry) = (entered.action, entered.premium);
        let on_spot = risk.stop_on_underlying();
        let by_steps = risk
            .trailing
            .as_ref()
            .filter(|_| !on_spot)
            .zip(self.initial)
            .and_then(|(rule, initial)| trailed(rule, action, entry, initial, self.best));
        let by_lock = risk
            .lock_and_trail
            .as_ref()
            .and_then(|lock| locked(lock, action, entry, self.best));
        for level in [by_steps, by_lock].into_iter().flatten() {
            self.tighten(action, level);
        }
        self.trail_spot(risk, entered);
    }

    fn trail_spot(&mut self, risk: &LegRisk, entered: Entered) {
        let steps = risk.trailing.as_ref();
        let spot_steps = steps.filter(|_| risk.stop_on_underlying());
        let spot_trail = spot_steps
            .zip(self.spot.initial)
            .zip(entered.spot)
            .and_then(|((rule, initial), from)| {
                let action = spot_action(entered.bullish);
                trailed(rule, action, from, initial, self.spot.best)
            });
        if let Some(level) = spot_trail {
            let action = spot_action(entered.bullish);
            let tightened = self
                .spot
                .stop
                .map_or(level, |stop| tighter(action, stop, level));
            self.spot.stop = Some(tightened);
        }
    }

    fn tighten(&mut self, action: Action, level: i128) {
        self.stop = Some(self.stop.map_or(level, |stop| tighter(action, stop, level)));
    }

    pub fn stop_of(&self, fill: u32) -> Option<i128> {
        self.stop.filter(|_| self.fill() == Some(fill))
    }

    pub fn judged_of(&self, fill: u32) -> Option<i64> {
        self.judged.filter(|_| self.fill() == Some(fill))
    }

    pub fn stops(&self) -> (Option<i128>, Option<i128>) {
        (self.stop, self.spot.stop)
    }

    pub fn knows_underlying(&self) -> bool {
        self.entered.is_some_and(|entered| entered.spot.is_some())
    }

    pub fn has_stop(&self) -> bool {
        self.stop.is_some() || self.spot.stop.is_some() || self.delta_stop
    }

    pub fn move_to_entry(&mut self) {
        if let Some(entered) = self.entered {
            self.tighten(entered.action, entry_level(entered.premium));
        }
    }
}

fn spot_target(level: &LegLevel, entered: Entered, spot: Option<i64>) -> bool {
    entered.spot.zip(spot).is_some_and(|(from, spot)| {
        let found = underlying_level(level, Bound::Target, entered.bullish, from);
        let action = spot_action(entered.bullish);
        found.is_some_and(|found| reached(found, Bound::Target, action, spot))
    })
}

fn target(risk: &LegRisk, entered: Entered, reading: Reading) -> Option<Breach> {
    let level = risk.target.as_ref()?;
    let (action, price) = (entered.action, reading.premium);
    if let Some(level) = scaled_level(level, Bound::Target, action, entered.premium) {
        return reached(level, Bound::Target, action, price)
            .then_some(Breach::Target { level: Some(level) });
    }
    let by_spot = spot_target(level, entered, reading.spot);
    let by_delta = reading
        .delta
        .is_some_and(|delta| delta_reached(level, Bound::Target, action, delta));
    (by_spot || by_delta).then_some(Breach::Target { level: None })
}
