use crate::whatif::blind::{BlindSeen, packs, told_apart_json};
use crate::whatif::breaks::{BreaksSeen, breaks_json};
use crate::whatif::by_kind::{kinds_json, levels_json, said_of_the_levels};
use crate::whatif::by_year::years_json;
use crate::whatif::cooling::{CooledSeen, cooling_json};
use crate::whatif::days_behind::{DaysBehindSeen, days_behind_json};
use crate::whatif::given::{BETWEEN, LEARNS_AT};
use crate::whatif::given_seen::{GivenSeen, HoldsAt, given_told};
use crate::whatif::judging::{Answered, BEFORE_THE_FIRST, DECIDES, every_start};
use crate::whatif::last_half_seen::{HalfSeen, half_holds};
use crate::whatif::last_hour::{LastHourSeen, last_hour_json};
use crate::whatif::mark::Mark;
use crate::whatif::nights_report::nights_json;
use crate::whatif::nights_seen::NightSeen;
use crate::whatif::own_part::{OwnPartSeen, own_part_json};
use crate::whatif::parts::{Part, Parts, RealDaysSeen};
use crate::whatif::pays::{PaysSeen, pays_json};
use crate::whatif::peaks::{PeaksSeen, peaks_json};
use crate::whatif::pin::{PinSeen, pin_mark};
use crate::whatif::planned::{HourSeen, hours_json};
use crate::whatif::priced_later::priced_later_json;
use crate::whatif::priced_seen::{EXPIRY_DAY_CLOSES_BY, PricedSeen, holds, priced_marks, watched};
use crate::whatif::ranges::{Gate, THIRDS, gate, groups_without_a_day, marks, past_days};
use crate::whatif::reached::{ReachedSeen, reached_json};
use crate::whatif::right_tool::RightToolSeen;
use crate::whatif::right_tool_report::right_tool_json;
use crate::whatif::seen::Seen;
use crate::whatif::sharp_ends::{SharpSeen, sharp_json};
use crate::whatif::shock_timing::TimingSeen;
use crate::whatif::shock_timing_report::timing_json;
use crate::whatif::small_seen::{SmallSeen, small_marks};
use crate::whatif::stacks::{StacksSeen, stacks_json};
use crate::whatif::stays::{StaysSeen, stays_json};
use crate::whatif::swap::{SwapSeen, swap_json};
use crate::whatif::ten::TenSeen;
use crate::whatif::ten_marks::ten_json;
use crate::whatif::waking::waking_json;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use time::Date;

pub const NOT_CHOSEN_ON: [i32; 3] = [2023, 2025, 2026];
const GIVEN: [(Part, &str, [usize; 5]); 2] = [
    (Part::Given, "what_if_a_share_moves", LEARNS_AT),
    (
        Part::GivenBetween,
        "what_if_a_share_moves_half_an_hour_later",
        BETWEEN,
    ),
];

pub fn clock(start: usize) -> String {
    let minute = 9 * 60 + 15 + start;
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

fn listed(marks: &[Mark]) -> Vec<Value> {
    marks.iter().map(Mark::json).collect()
}

struct AllDays<'a> {
    found: &'a [Answered<Parts>],
    asked: &'a [Part],
}

pub struct Judged {
    pub gate: Gate,
    pub later_years: Gate,
    pub prices_hold: Option<bool>,
    pub to_watch: usize,
    pub without_a_day: Vec<&'static str>,
    pub thirds: [bool; THIRDS.len()],
    pub last_half: Option<bool>,
    pub blind: Option<[Value; 2]>,
    pub levels: Option<String>,
    pub a_share: HoldsAt,
    pub json: Value,
}

impl Judged {
    pub fn said_to_watch(&self) -> String {
        match self.to_watch {
            0 => "No mark holds by the wider limit alone.".to_string(),
            1 => "1 mark holds by the wider limit alone.".to_string(),
            many => format!("{many} marks hold by the wider limit alone."),
        }
    }

    pub fn said_without_a_day(&self) -> String {
        match self.without_a_day.as_slice() {
            [] => String::new(),
            names => format!(" NO DAY AT ALL IN THE GROUPS: {}.", names.join(", ")),
        }
    }
}

impl AllDays<'_> {
    fn at<T: Clone>(
        &self,
        start: usize,
        of: impl Fn(&Parts) -> Option<&T>,
        holds: impl Fn(i32) -> bool,
    ) -> Vec<T> {
        let found = self.found.iter().filter(|day| day.start == start);
        let found = found.filter(|day| holds(day.date.year()));
        let found = found.filter_map(|day| of(day.found.as_ref().ok()?).cloned());
        found.collect()
    }

    fn every<T: Clone>(&self, of: impl Fn(&Parts) -> Option<&T>) -> Vec<T> {
        let found = self.found.iter();
        let found = found.filter_map(|day| of(day.found.as_ref().ok()?).cloned());
        found.collect()
    }

    fn marks(&self, start: usize, holds: impl Fn(i32) -> bool + Copy) -> Vec<Mark> {
        let seen: Vec<Seen> = self.at(start, |parts| parts.seen.as_ref(), holds);
        let mut marks = marks(&seen);
        if start == DECIDES {
            let pins: Vec<PinSeen> = self.every(|parts| parts.pin.as_ref());
            let mut pins = pins;
            pins.retain(|pin| holds(pin.date.year()));
            if !pins.is_empty() {
                marks.push(pin_mark(&pins));
            }
        }
        marks
    }

    fn start(&self, start: usize, whole: Part) -> Value {
        let mut report = Map::new();
        let every = |_: i32| true;
        if self.asked.contains(&whole) {
            let seen: Vec<Seen> = self.at(start, |parts| parts.seen.as_ref(), every);
            report.insert("days".to_string(), json!(seen.len()));
            let without = groups_without_a_day(&seen);
            report.insert("groups_without_a_day".to_string(), json!(without));
            report.insert("past_days_to_draw_from".to_string(), past_days(&seen));
            report.insert("by_kind_of_day".to_string(), kinds_json(&seen));
            let mornings = seen.iter().map(|day| (day.date, day.waking));
            report.insert("mornings_that_woke".to_string(), waking_json(mornings));
            report.insert("whole_day_by_year".to_string(), years_json(&seen));
            report.insert("days_below_the_paths".to_string(), levels_json(&seen));
            let halted = seen.iter().filter(|day| day.ended.is_some());
            let halted: Vec<String> = halted.map(|day| day.date.to_string()).collect();
            report.insert("days_that_halted".to_string(), json!(halted));
            if self.found.iter().any(|day| day.form.like_morning) {
                let few = seen.iter().filter(|day| day.few_began_alike);
                let few: Vec<String> = few.map(|day| day.date.to_string()).collect();
                report.insert("days_with_too_few_that_began_alike".to_string(), json!(few));
            }
            report.insert(
                "marks".to_string(),
                json!(listed(&self.marks(start, every))),
            );
        }
        if self.asked.contains(&Part::Prices) {
            let priced: Vec<PricedSeen> =
                self.at(start, |parts| parts.priced.as_ref()?.as_ref().ok(), every);
            let marks = priced_marks(&priced);
            let found = json!({
                "days": priced.len(),
                "expiry_day_closes_by": EXPIRY_DAY_CLOSES_BY,
                "holds": holds(&marks),
                "marks": listed(&marks),
            });
            report.insert("prices".to_string(), found);
        }
        if self.asked.contains(&Part::Cooling) {
            let cooled: Vec<CooledSeen> = self.at(start, |parts| parts.cooled.as_ref(), every);
            report.insert("cooling".to_string(), cooling_json(&cooled));
        }
        Value::Object(report)
    }

    fn left_out(&self) -> Value {
        let mut reasons: BTreeMap<&str, BTreeMap<String, Vec<String>>> = BTreeMap::new();
        for day in self.found {
            if let Err(why) = &day.found {
                let starts = reasons.entry(why).or_default();
                starts
                    .entry(clock(day.start))
                    .or_default()
                    .push(day.date.to_string());
            }
        }
        json!(reasons)
    }
}

fn nights_told(all: &AllDays<'_>) -> Value {
    let asked = |day: &Answered<Parts>| Some((day.date, day.found.as_ref().ok()?.night.clone()?));
    let nights: Vec<(Date, Result<NightSeen, &'static str>)> =
        all.found.iter().filter_map(asked).collect();
    let mut left_out: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (date, why) in nights
        .iter()
        .filter_map(|(date, night)| Some((date, night.as_ref().err()?)))
    {
        left_out.entry(why).or_default().push(date.to_string());
    }
    let seen: Vec<NightSeen> = nights
        .into_iter()
        .filter_map(|(_, night)| night.ok())
        .collect();
    let mut told = nights_json(&seen);
    told["left_out"] = json!(left_out);
    told
}

pub fn judged(found: &[Answered<Parts>], asked: &[Part]) -> Judged {
    let all = AllDays { found, asked };
    let every = all.marks(DECIDES, |_| true);
    let later = all.marks(DECIDES, |year| NOT_CHOSEN_ON.contains(&year));
    let judged: Vec<Seen> = all.at(DECIDES, |parts| parts.seen.as_ref(), |_| true);
    let (gate, later_years) = (gate(&every), crate::whatif::ranges::gate(&later));
    let mut json = Map::new();
    let gated = |gate: &Gate| {
        json!({
            "passes": gate.passes,
            "missing": gate.missing,
            "failed": gate.failed,
            "to_watch": gate.watched,
        })
    };
    let told = |starts: &[usize], whole: Part| -> Map<String, Value> {
        let starts = starts.iter();
        starts
            .map(|start| (clock(*start), all.start(*start, whole)))
            .collect()
    };
    json.insert(
        "starts".to_string(),
        json!(told(&every_start(), Part::Marks)),
    );
    if asked.contains(&Part::EarlyStarts) {
        let early = told(&BEFORE_THE_FIRST, Part::EarlyStarts);
        json.insert("starts_before_the_first".to_string(), json!(early));
    }
    let (mut prices_hold, mut to_watch) = (None, gate.watched.len());
    if asked.contains(&Part::Prices) {
        let priced: Vec<PricedSeen> = all.at(
            DECIDES,
            |parts| parts.priced.as_ref()?.as_ref().ok(),
            |_| true,
        );
        let marks = priced_marks(&priced);
        prices_hold = Some(!marks.is_empty() && holds(&marks));
        to_watch += watched(&marks);
    }
    if asked.contains(&Part::Marks) {
        json.insert("gate".to_string(), gated(&gate));
        let years = json!({
            "years": NOT_CHOSEN_ON,
            "gate": gated(&later_years),
            "marks": listed(&later),
        });
        json.insert("years_it_was_not_chosen_on".to_string(), years);
    }
    if asked.contains(&Part::Ten) {
        let ten: Vec<TenSeen> = all.every(|parts| parts.ten.as_ref());
        json.insert("ten_closest".to_string(), ten_json(&ten));
    }
    if asked.contains(&Part::Small) {
        let small: Vec<SmallSeen> = all.every(|parts| parts.small.as_ref());
        let marks = small_marks(&small);
        let passes = !marks.is_empty() && marks.iter().all(|mark| mark.passes);
        let found = json!({"days": small.len(), "passes": passes, "marks": listed(&marks)});
        json.insert("small_moves".to_string(), found);
    }
    if asked.contains(&Part::Reached) {
        let reached: Vec<ReachedSeen> = all.every(|parts| parts.reached.as_ref());
        json.insert("lines_reached".to_string(), reached_json(&reached));
    }
    if asked.contains(&Part::Peaks) {
        let peaks: Vec<PeaksSeen> = all.every(|parts| parts.peaks.as_ref());
        json.insert("peaks_that_came_back".to_string(), peaks_json(&peaks));
    }
    if asked.contains(&Part::Stays) {
        let stays: Vec<StaysSeen> = all.every(|parts| parts.stays.as_ref());
        json.insert("the_closest_all_day".to_string(), stays_json(&stays));
    }
    if asked.contains(&Part::Stacks) {
        let stacks: Vec<StacksSeen> = all.every(|parts| parts.stacks.as_ref());
        json.insert("the_majority".to_string(), stacks_json(&stacks));
    }
    if asked.contains(&Part::Swap) {
        let swap: Vec<SwapSeen> = all.every(|parts| parts.swap.as_ref());
        let width = all.every(|parts| parts.width.as_ref());
        let told = swap_json(&swap, &width, &all.every(|parts| parts.gap.as_ref()));
        json.insert("where_the_width_of_the_prices_comes_from".to_string(), told);
    }
    if asked.contains(&Part::OwnPart) {
        let own: Vec<OwnPartSeen> = all.every(|parts| parts.own_part.as_ref());
        json.insert(
            "the_own_part_of_volatility".to_string(),
            own_part_json(&own),
        );
    }
    if asked.contains(&Part::DaysBehind) {
        let days: Vec<DaysBehindSeen> = all.every(|parts| parts.days_behind.as_ref());
        json.insert(
            "the_days_behind_each_edge".to_string(),
            days_behind_json(&days),
        );
    }
    if asked.contains(&Part::PricesLater) {
        let later: Vec<PricedSeen> = all.every(|parts| parts.priced_later.as_ref()?.as_ref().ok());
        json.insert(
            "prices_with_more_days_left".to_string(),
            priced_later_json(&later),
        );
    }
    if asked.contains(&Part::Nights) {
        json.insert("over_the_night".to_string(), nights_told(&all));
    }
    if asked.contains(&Part::RightTool) {
        let days: Vec<&RightToolSeen> = all
            .found
            .iter()
            .filter_map(|day| day.found.as_ref().ok()?.right_tool.as_ref())
            .collect();
        json.insert(
            "how_often_a_right_tool_holds".to_string(),
            right_tool_json(&days),
        );
    }
    if asked.contains(&Part::ShockTiming) {
        let timing: Vec<TimingSeen> = all.every(|parts| parts.timing.as_ref());
        json.insert("early_and_late_shocks".to_string(), timing_json(&timing));
    }
    if asked.contains(&Part::SharpMoves) {
        let sharp: Vec<SharpSeen> = all.every(|parts| parts.sharp.as_ref());
        json.insert("after_sharp_moves".to_string(), sharp_json(&sharp));
    }
    if asked.contains(&Part::RealDays) {
        let days: Vec<RealDaysSeen> = all.every(|parts| parts.real_days.as_ref());
        let breaks: Vec<BreaksSeen> = days.iter().map(|day| day.breaks).collect();
        let last: Vec<LastHourSeen> = days.iter().filter_map(|day| day.last_hour).collect();
        let hours: Vec<HourSeen> = days.into_iter().flat_map(|day| day.hours).collect();
        let told = json!({
            "judges": false,
            "trap": breaks_json(&breaks),
            "forced_closing": last_hour_json(&last, breaks.len()),
            "anticipation": hours_json(&hours),
        });
        json.insert("three_things_of_real_days".to_string(), told);
    }
    let mut a_share = HoldsAt::default();
    for (part, name, from) in GIVEN {
        if asked.contains(&part) {
            let given: Vec<GivenSeen> = all.every(|parts| Some(&parts.given)).concat();
            let (told, holds) = given_told(&given, &from);
            json.insert(name.to_string(), told);
            a_share = a_share.joined(holds);
        }
    }
    if asked.contains(&Part::Pays) {
        let pays: Vec<PaysSeen> = all.every(|parts| parts.pays.as_ref());
        json.insert("the_straddle_on_expiry_days".to_string(), pays_json(&pays));
    }
    let mut last_half = None;
    if asked.contains(&Part::LastHalf) {
        let seen: Vec<HalfSeen> = all.every(|parts| parts.last_half.as_ref());
        let (passes, report) = half_holds(&seen);
        last_half = Some(passes);
        json.insert("last_half_of_monthly_expiries".to_string(), report);
    }
    let mut blind = None;
    if asked.contains(&Part::Blind) {
        let seen: Vec<BlindSeen> = all.every(|parts| parts.blind.as_ref());
        json.insert("told_apart".to_string(), told_apart_json(&seen));
        blind = Some(packs(&seen));
    }
    json.insert("left_out".to_string(), all.left_out());
    let thirds = THIRDS.map(|third| {
        let mut of = every.iter().filter(|mark| mark.group == third).peekable();
        of.peek().is_some() && of.all(|mark| mark.passes)
    });
    Judged {
        gate,
        later_years,
        prices_hold,
        to_watch,
        without_a_day: groups_without_a_day(&judged),
        thirds,
        last_half,
        levels: said_of_the_levels(&judged),
        a_share,
        blind,
        json: Value::Object(json),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/paths_report.rs"]
mod tests;
