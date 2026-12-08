use super::document::{Action, Leg};
use super::levels::{
    Bound, entry_level, favourable, locked, reached, scaled_level, tighter, trailed,
};

#[derive(Debug, Clone, Default)]
pub(super) struct Guard {
    fill: Option<u32>,
    initial: Option<i128>,
    stop: Option<i128>,
    best: i64,
    judged: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Breach {
    Stop { moved: bool, level: Option<i128> },
    Target { level: i128 },
}

impl Guard {
    pub(super) fn follow(&mut self, fill: u32, leg: &Leg, action: Action, entry: i64) {
        if self.fill == Some(fill) {
            return;
        }
        let initial = leg
            .risk
            .stop_loss
            .as_ref()
            .and_then(|level| scaled_level(level, Bound::Stop, action, entry));
        *self = Self {
            fill: Some(fill),
            initial,
            stop: initial,
            best: 0,
            judged: None,
        };
    }

    pub(super) fn judge(
        &mut self,
        leg: &Leg,
        action: Action,
        entry: i64,
        price: i64,
        trailing: bool,
    ) -> Option<Breach> {
        self.judged = Some(price);
        if let Some(stop) = self
            .stop
            .filter(|stop| reached(*stop, Bound::Stop, action, price))
        {
            let moved = self.stop != self.initial;
            let level = Some(stop);
            return Some(Breach::Stop { moved, level });
        }
        let target = leg.risk.target.as_ref();
        let target = target.and_then(|level| scaled_level(level, Bound::Target, action, entry));
        if let Some(level) = target.filter(|level| reached(*level, Bound::Target, action, price)) {
            return Some(Breach::Target { level });
        }
        self.best = self.best.max(favourable(action, entry, price));
        if trailing {
            self.trail(leg, action, entry);
        }
        None
    }

    fn trail(&mut self, leg: &Leg, action: Action, entry: i64) {
        let by_steps = leg
            .risk
            .trailing
            .as_ref()
            .zip(self.initial)
            .and_then(|(rule, initial)| trailed(rule, action, entry, initial, self.best));
        let by_lock = leg
            .risk
            .lock_and_trail
            .as_ref()
            .and_then(|lock| locked(lock, action, entry, self.best));
        for level in [by_steps, by_lock].into_iter().flatten() {
            self.tighten(action, level);
        }
    }

    fn tighten(&mut self, action: Action, level: i128) {
        self.stop = Some(self.stop.map_or(level, |stop| tighter(action, stop, level)));
    }

    pub(super) fn stop_of(&self, fill: u32) -> Option<i128> {
        self.stop.filter(|_| self.fill == Some(fill))
    }

    pub(super) fn judged_of(&self, fill: u32) -> Option<i64> {
        self.judged.filter(|_| self.fill == Some(fill))
    }

    pub(super) fn has_stop(&self) -> bool {
        self.stop.is_some()
    }

    pub(super) fn move_to_entry(&mut self, action: Action, entry: i64) {
        self.tighten(action, entry_level(entry));
    }
}
