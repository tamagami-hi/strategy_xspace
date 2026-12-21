use super::expressions::Expressions;
use super::strategy::Strategy;
use crate::expr::{Bar, Timeframe};

impl Expressions {
    fn seed_daily(&mut self, sessions: &[Bar]) {
        for condition in self.every_mut() {
            for place in 0..condition.feeds.len() {
                let feed = &condition.feeds[place];
                if feed.timeframe != Timeframe::Day {
                    continue;
                }
                let from = sessions.len().saturating_sub(feed.samples);
                condition.evaluator.seed(place, &sessions[from..]);
            }
        }
    }
}

impl Strategy<'_> {
    pub fn seed_daily(&mut self, sessions: &[Bar]) {
        if let Some(mut expressions) = self.expressions() {
            expressions.seed_daily(sessions);
        }
    }
}
