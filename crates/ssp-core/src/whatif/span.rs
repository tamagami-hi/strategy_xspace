use crate::archive::chain::columns::Side;
use crate::whatif::average::Moment;
use crate::whatif::cut::{Cut, Point, Prices, cut};
use crate::whatif::judge::{Judged, Missed};
use crate::whatif::nights::{Evening, Morning};
use crate::whatif::rules::{Ahead, Rule};
use crate::whatif::still::Still;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

pub const RULES: [&str; 2] = ["m", "k"];
pub type Pair<T> = [T; RULES.len()];
pub const SIMPLE: Pair<Rule> = [Rule::Moves, Rule::Keeps];
const HEIGHTS_OUT: RangeInclusive<f64> = 1.0..=2.0;
const SIDES: [Side; 2] = [Side::Call, Side::Put];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strikes {
    AtTheMoney,
    FurtherOut,
}

impl Strikes {
    pub const ALL: [Self; 2] = [Self::AtTheMoney, Self::FurtherOut];

    pub fn name(self) -> &'static str {
        match self {
            Self::AtTheMoney => "at_the_money",
            Self::FurtherOut => "further_out",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Traded {
    pub options: u32,
    pub lost: f64,
    pub errors: Pair<f64>,
    pub clock: Pair<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sums {
    pub options: u32,
    pub time_value: f64,
    pub movement: f64,
    pub heights: f64,
    pub lean: f64,
    pub errors: Pair<f64>,
    pub time: Pair<f64>,
    pub clock: Pair<f64>,
    pub traded: Traded,
}

fn add(sums: &mut Pair<f64>, more: Pair<f64>) {
    for (sum, more) in sums.iter_mut().zip(more) {
        *sum += more;
    }
}

impl Sums {
    fn add(&mut self, option: Self) {
        self.options += option.options;
        self.time_value += option.time_value;
        self.lean += option.lean;
        add(&mut self.errors, option.errors);
        add(&mut self.time, option.time);
        add(&mut self.clock, option.clock);
        self.traded.options += option.traded.options;
        self.traded.lost += option.traded.lost;
        add(&mut self.traded.errors, option.traded.errors);
        add(&mut self.traded.clock, option.traded.clock);
    }
}

#[derive(Debug)]
pub struct Span<'a> {
    start: Cut,
    end: Cut,
    standing: Moment,
    then: &'a Prices,
    now: &'a Prices,
}

impl<'a> Span<'a> {
    pub fn of(day: &'a Judged, (from, to): (u64, u64)) -> Result<Self, String> {
        let start = day.cut(from).map_err(|reason| format!("start_{reason}"))?;
        let end = day.cut(to).map_err(|reason| format!("end_{reason}"))?;
        let prices = |second| day.prices(second).ok_or("no_frame");
        Ok(Self {
            standing: day.timed().standing(&start, to),
            start,
            end,
            then: prices(from)?,
            now: prices(to)?,
        })
    }

    pub fn over_night(evening: &'a Evening, morning: &'a Morning) -> Result<Self, String> {
        let (timed, second) = (&evening.timed, morning.second);
        let to = timed.moment(&morning.minutes, second);
        let to = to.ok_or("morning_no_index")?;
        let end = cut(&morning.prices, to);
        Ok(Self {
            standing: timed.standing(&evening.cut, second),
            start: evening.cut.clone(),
            end: end.map_err(|reason| format!("morning_{}", reason.name()))?,
            then: &evening.prices,
            now: &morning.prices,
        })
    }

    pub fn passed(&self, rules: Pair<Rule>, missed: &mut Missed) -> BTreeMap<Strikes, Sums> {
        let mut miss = |reason: &str| *missed.entry(reason.to_string()).or_default() += 1;
        let mut found = BTreeMap::new();
        let smooth = [&self.start, &self.end].map(|read| smoothed(read, &self.start));
        let option = |side, strike| self.option(rules, &smooth, side, strike);
        let settles_at = self.start.settles_at();
        let strikes = self.then.strikes.iter().copied();
        let nearest = strikes.clone().min_by(|a, b| {
            let away = |strike: &f64| (strike - settles_at).abs();
            away(a).total_cmp(&away(b))
        });
        let pair = nearest.map(|strike| SIDES.map(|side| option(side, strike)));
        match pair {
            Some([Some(mut call), Some(put)]) => {
                call.add(put);
                found.insert(Strikes::AtTheMoney, call);
            }
            _ => miss("no_pair_at_the_money"),
        }
        let mut out = Sums {
            movement: self.moved().movement(),
            heights: self.heights(),
            ..Sums::default()
        };
        for strike in strikes {
            let place = self.start.place(strike);
            let heights = place.map(|x| x.abs() / self.start.height);
            if heights.is_some_and(|heights| HEIGHTS_OUT.contains(&heights)) {
                let side = SIDES[usize::from(strike < settles_at)];
                if let Some(sums) = option(side, strike) {
                    out.add(sums);
                }
            }
        }
        match out.options {
            0 => miss("nothing_further_out"),
            _ => {
                found.insert(Strikes::FurtherOut, out);
            }
        }
        found
    }

    fn moved(&self) -> Ahead<'_> {
        Ahead::at_forward(&self.start, self.end.moment, self.end.forward)
    }

    fn heights(&self) -> f64 {
        self.moved().movement() / (self.start.height * self.start.moment.tau.sqrt())
    }

    fn option(
        &self,
        rules: Pair<Rule>,
        [from, to]: &[Cut; 2],
        side: Side,
        strike: f64,
    ) -> Option<Sums> {
        let before = self.then.price(side, strike)?;
        let takes = |[m, k]: Pair<Rule>| {
            let of = |rule| Still::new(&self.start, rule).takes(self.standing, side, strike);
            Some([of(m)?, of(k)?])
        };
        let real = (&self.start, &self.end);
        let [lean, _] = put_back((from, to), SIMPLE, self.standing, (side, strike))?;
        let clock = takes(SIMPLE)?;
        let as_traded = |after: f64| {
            let moved = self.moved();
            let off = |rule| {
                let sigma = moved.sigma(strike, rule)?;
                Some(after - moved.price(side, strike, sigma)?)
            };
            Some(Traded {
                options: 1,
                lost: before - after,
                errors: [off(rules[0])?, off(rules[1])?],
                clock,
            })
        };
        Some(Sums {
            options: 1,
            time_value: Still::new(&self.start, Rule::Moves)
                .premium(side, strike)?
                .time,
            movement: self.moved().movement(),
            heights: self.heights(),
            lean,
            errors: put_back(real, rules, self.standing, (side, strike))?,
            time: takes(rules)?,
            clock,
            traded: self
                .now
                .price(side, strike)
                .and_then(as_traded)
                .unwrap_or_default(),
        })
    }
}

fn put_back(
    (start, end): (&Cut, &Cut),
    [moves, keeps]: Pair<Rule>,
    standing: Moment,
    (side, strike): (Side, f64),
) -> Option<Pair<f64>> {
    let stood = Ahead::new(start, standing);
    let moved = Ahead::at_forward(start, end.moment, end.forward);
    let off = |place: f64, held: &Ahead<'_>, rule: Rule| {
        let predicted = end.drawn_at(place, |x| stood.sigma(held.strike_at(x), rule))?;
        let price = |sigma| stood.price(side, strike, sigma);
        Some(price(end.at(place)?)? - price(predicted)?)
    };
    Some([
        off(standing.place(strike, start.forward)?, &stood, moves)?,
        off(end.place(strike)?, &moved, keeps)?,
    ])
}

fn smoothed(read: &Cut, from: &Cut) -> Cut {
    let bend = from.curve.unwrap_or(0.0) / from.height.powi(2);
    let smile = |x: f64| from.height + from.tilt * x + bend * x * x;
    let points = read.points.iter().map(|point| Point {
        sigma: smile(point.x),
        ..*point
    });
    Cut {
        points: points.filter(|point| point.sigma > 0.0).collect(),
        ..read.clone()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/span.rs"]
mod tests;
