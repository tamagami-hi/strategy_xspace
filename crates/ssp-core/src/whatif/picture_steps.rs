use crate::whatif::past::minute_of;
use crate::whatif::picture::Drawn;
use crate::whatif::picture_report::{HOUR, SOON, Told, rounded, shown, side_name};
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::MINUTE;
use crate::whatif::steps::Steps;
use serde_json::{Map, Value, json};

const A_DAY: u64 = 24 * 60 * MINUTE;
const NEXT_MORNING: u64 = 5 * MINUTE;

fn clock_of(named: &str) -> &str {
    named.split_once(' ').map_or(named, |(_, clock)| clock)
}

impl<D: PlayedDay> Told<'_, D> {
    fn steps(&self) -> Steps<'_> {
        Steps {
            known: self.known,
            behind: self.behind,
            dialled: self.dialled,
        }
    }

    fn later(&self) -> Vec<(String, u64)> {
        let marks = self.marks().into_iter();
        let mut later: Vec<(String, u64)> = marks
            .map(|minute| (self.clock(minute), self.ends(minute)))
            .collect();
        let day = self.known.day();
        let nights = (day.expiry - day.date).whole_days().unsigned_abs();
        if day.days_left == 1 {
            let morning = self.known.hours().open + nights * A_DAY + NEXT_MORNING;
            let minute = minute_of(day.expiry, morning);
            let clock = format!("{:02}:{:02}", minute / 60, minute % 60);
            later.push((format!("{} {clock}", day.expiry), morning));
        }
        later
    }

    fn strike_step(&self) -> Option<f64> {
        let strikes = &self.known.prices().strikes;
        let steps = strikes.windows(2).map(|pair| pair[1] - pair[0]);
        steps.min_by(f64::total_cmp)
    }

    pub(super) fn now(&self, drawn: &Drawn) -> Value {
        let (steps, of) = (self.steps(), drawn.contract);
        let taken = self.later().into_iter().map(|(clock, second)| {
            let takes = steps.takes(of, second).and_then(rounded);
            (clock, json!(takes))
        });
        let step = self.strike_step();
        let moved = |sign: f64| {
            let moved = steps.moved(of, sign * step?);
            Some(json!({
                "its_volatility_held": moved.held.and_then(rounded),
                "with_the_smile": moved.with_the_smile.and_then(rounded),
            }))
        };
        let good = |minutes: usize| {
            let held = minutes < self.picture.paths.minutes();
            let makes = held.then(|| steps.makes_good(&[of], minutes as u64))?;
            Some(json!({
                "up": makes.up.and_then(rounded),
                "down": makes.down.and_then(rounded),
            }))
        };
        let premium = steps.premium(of);
        let formula = steps.by_the_formula(of);
        json!({
            "worth_now": premium.and_then(|premium| rounded(premium.worth)),
            "time_value": premium.and_then(|premium| rounded(premium.time)),
            "time_takes_by": taken.collect::<Map<String, Value>>(),
            "one_strike": step,
            "one_strike_up": moved(1.0),
            "one_strike_down": moved(-1.0),
            "one_point_of_volatility": steps.by_a_point(of).and_then(rounded),
            "the_move_that_makes_good": {
                "15_minutes": good(SOON),
                "60_minutes": good(HOUR),
            },
            "by_the_formula": formula.map(|(volatility, values)| json!({
                "volatility": volatility,
                "delta": values.delta,
                "gamma": values.gamma,
                "theta": values.theta,
                "vega": values.vega,
            })),
        })
    }

    pub(super) fn steps_text(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let (later, step) = (self.later(), self.strike_step());
        let heads = later
            .iter()
            .map(|(clock, _)| format!("{:>12}", clock_of(clock)));
        let heads: String = heads.collect();
        let up_down = step.map_or(String::new(), |step| {
            format!("{:>12}{:>12}", format!("+{step}"), format!("-{step}"))
        });
        lines.push(format!(
            "{:<24}{heads}{up_down}",
            "time takes, a step gives"
        ));
        for drawn in &self.picture.options {
            let (steps, of) = (self.steps(), drawn.contract);
            let name = format!("{} {}", of.strike, side_name(of.side));
            let taken = later.iter().map(|(_, second)| {
                let takes = steps.takes(of, *second).and_then(rounded);
                format!("{:>12}", shown(takes))
            });
            let taken: String = taken.collect();
            let moves = step.map_or(String::new(), |step| {
                let moved = [step, -step].map(|by| steps.moved(of, by).with_the_smile);
                let moved = moved.map(|moved| shown(moved.and_then(rounded)));
                format!("{:>12}{:>12}", moved[0], moved[1])
            });
            lines.push(format!("{name:<24}{taken}{moves}"));
        }
        lines
    }
}
