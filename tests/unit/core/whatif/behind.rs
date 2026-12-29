use super::*;
use crate::archive::chain::columns::Side;
use crate::whatif::along::tests::OneRule;
use crate::whatif::clock::{LeastDays, Past};
use crate::whatif::cut::Prices;
use crate::whatif::cut::tests::{exact, value};
use crate::whatif::days::{Index, TradingDays};
use crate::whatif::form::Shape;
use crate::whatif::known::{Before, Evening, Known};
use crate::whatif::made::{Market, Truth, weekdays};
use crate::whatif::past::{PastMinute, Smile};
use crate::whatif::past_day::{NightKind, PastDay};
use crate::whatif::played::{Closes, PlayedDay};
use crate::whatif::spot::{Minutes, tests::sessions};
use crate::whatif::walk::tests::{A_MINUTE, Bell, OPENS, trading};
use std::collections::BTreeMap;
use time::macros::date;

pub(crate) const TILT: f64 = -0.07;
pub(crate) const VIX: f64 = 14.0;
pub(crate) const RULE: OneRule = OneRule {
    shape: Shape::Slope,
    bent: true,
};
pub(crate) const REMEMBERS: Form = Form {
    remembers: true,
    ..Form::plain(120)
};

#[derive(Debug, Clone)]
pub(crate) struct MadeDay {
    pub day: Day,
    pub logs: Vec<f64>,
    pub heights: Vec<f64>,
    pub vix: f64,
    pub climbs: f64,
    pub ahead: f64,
    pub unread: Vec<usize>,
    pub untold: Vec<usize>,
}

pub(crate) struct World {
    pub days: Vec<MadeDay>,
    pub trading: TradingDays,
    pub past: Past,
    pub sessions: Vec<crate::tables::SessionRow>,
    rates: Vec<crate::tables::RiskFreeRateRow>,
    evenings: BTreeMap<Date, f64>,
}

pub(crate) fn height_at(at: usize, swing: f64) -> f64 {
    let along = at as f64 / 375.0;
    0.0085 * (swing * (along * 7.0).sin()).exp()
}

pub(crate) fn made_day(
    day: Day,
    bell: &mut Bell,
    (wild, drift, swing): (f64, f64, f64),
) -> MadeDay {
    let mut logs = vec![25_000.0_f64.ln()];
    for _ in 0..375 {
        let step = VIX / 100.0 * A_MINUTE * (wild * bell.drawn() + drift);
        logs.push(logs.last().unwrap() + step);
    }
    MadeDay {
        day,
        logs,
        heights: (0..=375).map(|at| height_at(at, swing)).collect(),
        vix: VIX,
        climbs: 0.0,
        ahead: 1.0,
        unread: Vec::new(),
        untold: Vec::new(),
    }
}

impl MadeDay {
    fn vix_at(&self, at: usize) -> f64 {
        self.vix * (self.climbs * at as f64 / 375.0).exp()
    }
}

impl World {
    pub(crate) fn of(dates: &[Date], days: Vec<MadeDay>) -> Self {
        let market = Market::of(Truth::Moves, weekdays(date!(2021 - 01 - 04), 4));
        let held = crate::whatif::made::Held::of(market);
        Self {
            days,
            trading: trading(dates),
            past: held.past,
            sessions: sessions(),
            rates: held.rates,
            evenings: BTreeMap::new(),
        }
    }

    pub(crate) fn around(&self) -> judge::Known<'_> {
        judge::Known {
            index: Index::Nifty,
            trading: &self.trading,
            sessions: &self.sessions,
            rates: &self.rates,
            past: &self.past,
            evenings: &self.evenings,
        }
    }

    pub(crate) fn timed(&self, day: Day) -> Timed {
        Timed::of(day, &self.around()).unwrap()
    }

    pub(crate) fn table(&self) -> PastTable {
        PastTable::of(
            &self
                .days
                .iter()
                .flat_map(|day| self.rows(day))
                .collect::<Vec<_>>(),
        )
    }

    pub(crate) fn rows(&self, made: &MadeDay) -> Vec<PastMinute> {
        let timed = self.timed(made.day);
        let of = |at: usize| {
            let left = timed.clock.left(timed.hours.open + at as u64 * MINUTE);
            let smile = Smile {
                height_left: made.heights[at] * left.sqrt(),
                tilt: TILT,
                bend: None,
            };
            let read = at > 0 && at.is_multiple_of(5) && left > 0.0 && !made.unread.contains(&at);
            PastMinute {
                date: made.day.date,
                minute: OPENS + at as u16,
                expiry: made.day.expiry,
                days_left: made.day.days_left as u16,
                spot_paise: (!made.untold.contains(&at))
                    .then(|| (made.logs[at].exp() * 100.0).round() as i64),
                vix_x100: Some((made.vix_at(at) * 100.0).round() as i64),
                smile: read.then_some(smile),
                gap: Some(0.0),
            }
        };
        (0..made.logs.len()).map(of).collect()
    }

    pub(crate) fn behind(&self, day: Day, form: Form) -> Behind {
        let timed = self.timed(day);
        Behind::of((day, &timed), &self.table(), &self.around(), &[], form).unwrap()
    }

    pub(crate) fn known(&self, made: &MadeDay, at: usize) -> Known {
        let timed = self.timed(made.day);
        let before = Before {
            day: made.day,
            timed: &timed,
            evening: Evening {
                index: 25_000.0,
                vix: made.vix,
            },
        };
        let played = Played {
            made,
            timed: &timed,
        };
        Known::at(&played, timed.hours.open + at as u64 * MINUTE, before).unwrap()
    }
}

pub(crate) struct Played<'a> {
    pub made: &'a MadeDay,
    pub timed: &'a Timed,
}

impl Played<'_> {
    fn at(&self, second: u64) -> usize {
        ((second - self.timed.hours.open) / MINUTE) as usize
    }

    fn index(&self, at: usize) -> f64 {
        (self.made.logs[at].exp() * 100.0).round() / 100.0
    }
}

impl PlayedDay for Played<'_> {
    fn date(&self) -> Date {
        self.made.day.date
    }

    fn expiry(&self) -> Option<Date> {
        Some(self.made.day.expiry)
    }

    fn opened(&self, open: u64) -> Option<f64> {
        Some(self.index(self.at(open)))
    }

    fn closes(&self, ends: u64) -> Closes {
        let at = self.at(ends);
        Closes {
            index: (!self.made.untold.contains(&at)).then(|| self.index(at)),
            vix: Some(self.made.vix_at(at)),
        }
    }

    fn traded(&self, _: u64, ends: u64) -> Option<Prices> {
        let at = self.at(ends);
        let clock = &self.timed.clock;
        let open = self.timed.hours.open;
        let closes = (1..=at).map(|at| (open + at as u64 * MINUTE, self.index(at)));
        let moment = self.timed.moment(&Minutes::of_closes(closes), ends)?;
        assert!(clock.left(ends) > 0.0);
        let height = self.made.heights[at];
        let smile = |x: f64| (height + TILT * x + 0.9 * x * x).max(0.002);
        let forward = moment.index * self.made.ahead;
        let whole = exact(forward, moment, smile);
        let share = moment.settling.share();
        let side = |side| {
            let priced = |strike: &f64| {
                let rest = moment.settling.strike(*strike);
                let x = (rest / forward).ln() / moment.tau.sqrt();
                Some(share * value(side, forward, rest, moment, smile(x)))
            };
            whole.strikes.iter().map(priced).collect()
        };
        let (calls, puts) = (side(Side::Call), side(Side::Put));
        Some(Prices {
            calls,
            puts,
            ..whole
        })
    }
}

pub(crate) fn left(date: Date, expiry: Date, days_left: usize) -> Day {
    Day {
        date,
        expiry,
        days_left,
    }
}

pub(crate) fn others(dates: &[Date], bell: &mut Bell) -> Vec<MadeDay> {
    let of = |two: &[Date]| {
        let wild = (0.3 * bell.drawn()).exp();
        made_day(left(two[0], two[3], 3), bell, (wild, 0.0, 0.1))
    };
    dates.windows(4).map(of).collect()
}

#[test]
fn a_day_is_cut_at_fixed_times_wherever_the_play_begins() {
    let ends = |from, length| -> Vec<(usize, usize)> {
        let runs = runs(from, 375, length);
        runs.iter().map(|run| (run.from, run.to)).collect()
    };
    let quarter = [(30, 120), (120, 240), (240, 360), (360, 375)];
    assert_eq!(ends(30, 120), quarter);
    assert_eq!(ends(31, 120)[1..], quarter[1..]);
    assert_eq!(ends(120, 120), quarter[1..]);
    assert_eq!(ends(300, 60), [(300, 360), (360, 375)]);
    assert_eq!(ends(345, 90), [(345, 360), (360, 375)]);
    assert_eq!(ends(370, 60), [(370, 375)]);
    let stops = runs(30, 360, 120);
    assert_eq!(stops.last(), Some(&Run { from: 240, to: 360 }));
}

pub(super) fn with_one(days_left: usize, change: impl Fn(&mut MadeDay)) -> (World, Behind) {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let mut bell = Bell::new(3);
    let mut days = others(&dates[..130], &mut bell);
    let of = |at: usize| left(dates[at], dates[at + days_left], days_left);
    let mut one = made_day(of(70), &mut bell, (1.0, 0.0, 0.2));
    change(&mut one);
    days[70] = one;
    let world = World::of(&dates, days);
    let behind = world.behind(of(140), REMEMBERS);
    (world, behind)
}

fn lent(behind: &Behind, from: usize, to: usize) -> Option<Lent> {
    let [then] = behind.alike() else {
        panic!("{} days are alike", behind.alike().len());
    };
    behind.lent(then, Run { from, to }, from, &RULE)
}

pub(crate) fn a_clock_that_changes(on: Date) -> Past {
    let days = weekdays(date!(2021 - 12 - 01), 160).into_iter();
    let made = days.map(|date| {
        let morning = if date < on { 0.001 } else { 0.002 };
        let slots = (0..75).map(|slot| Some(if slot < 25 { morning } else { 0.001 }));
        let kind = match date.weekday() {
            time::Weekday::Monday => NightKind::Weekend,
            _ => NightKind::Ordinary,
        };
        PastDay {
            date,
            vix: 12.0,
            night: Some((kind, 0.004)),
            slots: slots.collect(),
            averaging_opens: Vec::new(),
            auction: None,
        }
    });
    let least = LeastDays {
        usual: 3,
        scored: 250,
        auctions: 1,
        nights: 1,
    };
    Past::new(made.collect(), least)
}

#[test]
fn a_past_day_is_read_by_the_clock_s_numbers_of_the_day_that_is_drawn() {
    let (mut world, _) = with_one(1, |_| {});
    world.past = a_clock_that_changes(date!(2022 - 05 - 16));
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let behind = world.behind(left(dates[140], dates[141], 1), REMEMBERS);
    let [then] = behind.alike() else {
        panic!("one day is alike");
    };
    let read_by = |date: Date| {
        let asked = (Index::Nifty, &world.sessions[..]);
        let clock = Clock::with_numbers_of(date, &world.past, &dates[70..=71], asked).unwrap();
        minutes_left(&clock, world.timed(world.days[70].day).hours.open, 375)
    };
    assert_eq!(then.left, read_by(dates[140]));
    assert!((then.left[100] - read_by(dates[70])[100]).abs() > 0.01);
}

#[test]
fn a_day_lends_no_run_that_crosses_a_missing_minute_or_a_missing_mark() {
    let (_, whole) = with_one(1, |_| {});
    assert_eq!(whole.left_out, []);
    let of = |from, to| lent(&whole, from, to).unwrap();
    assert_eq!((of(120, 240).own.len(), of(47, 120).own.len()), (120, 73));
    let (_, unread) = with_one(1, |day| day.unread = vec![200]);
    let (_, untold) = with_one(1, |day| day.untold = vec![201]);
    for behind in [&unread, &untold] {
        assert!(lent(behind, 30, 120).is_some());
        assert!(lent(behind, 120, 240).is_none());
        assert!(lent(behind, 240, 360).is_some());
    }
    assert!(lent(&unread, 199, 240).is_none());
    assert!(lent(&unread, 205, 240).is_some());
    assert!(lent(&untold, 201, 240).is_none());
    assert!(lent(&untold, 202, 240).is_some());
}

#[test]
fn from_three_o_clock_of_an_expiry_day_volatility_is_not_read_and_its_last_part_stays() {
    let late = |day: &mut MadeDay| day.unread = (346..=375).collect();
    let (_, expiry) = with_one(0, late);
    let own = lent(&expiry, 240, 360).unwrap().own;
    let three = 345 - 240 - 1;
    assert!(
        own[three - 20..=three]
            .windows(2)
            .all(|two| two[0] != two[1])
    );
    assert!(own[three..].iter().all(|part| *part == own[three]));
    let last = lent(&expiry, 360, 375).unwrap().own;
    assert!(last.iter().all(|part| *part == 1.0));
    let (_, before) = with_one(1, late);
    assert!(lent(&before, 240, 360).is_none());
}

#[test]
fn the_days_just_before_are_asked_for_the_week_and_only_if_they_end_the_evening_before() {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let (world, without) = with_one(1, |_| {});
    assert!(!without.knows_lately());
    let mut bell = Bell::new(4);
    let mut week = |from: usize, wild: f64| -> Vec<Walk> {
        let of = |at: usize| {
            let day = left(dates[at], dates[at + 1], 1);
            let made = made_day(day, &mut bell, (wild, 0.0, 0.1));
            let spot: Vec<Option<f64>> = made.logs.iter().map(|log| Some(log.exp())).collect();
            Walk::of(day.date, &spot, &vec![Some(VIX); spot.len()], Some(VIX))
        };
        (from..from + 5).map(of).collect()
    };
    let (calm, wild, early) = (week(135, 0.4), week(135, 2.5), week(134, 1.0));
    let day = left(dates[140], dates[141], 1);
    let timed = world.timed(day);
    let (table, around) = (world.table(), world.around());
    let behind =
        |recent: &[Walk]| Behind::of((day, &timed), &table, &around, recent, REMEMBERS).unwrap();
    let (calm, wild) = (behind(&calm), behind(&wild));
    assert!(calm.knows_lately() && wild.knows_lately());
    assert!(!behind(&early).knows_lately());
    let logs = &world.days[3].logs[..=60];
    let sizes = [&calm, &wild].map(|behind| behind.size(logs, 60, 0.14));
    assert!(sizes.iter().all(|size| *size > 0.0) && sizes[0] != sizes[1]);
}
