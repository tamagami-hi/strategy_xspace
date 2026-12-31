use crate::candles::replay_day::CandleReplayDay;
use crate::whatif::behind::Form;
use crate::whatif::blind::{BlindSeen, blind_seen};
use crate::whatif::breaks::{BreaksSeen, WholeDays, breaks_seen};
use crate::whatif::cooling::{CooledSeen, cooled_seen};
use crate::whatif::days_behind::{DaysBehindSeen, days_behind};
use crate::whatif::gap_gains::{GapSeen, gap_seen};
use crate::whatif::given::{BETWEEN, LEARNS_AT};
use crate::whatif::given_seen::{GivenSeen, LearntOf, given_seen};
use crate::whatif::judging::{Answered, BEFORE_THE_FIRST, DECIDES, Judging, Start, every_start};
use crate::whatif::last_half_seen::{HALF_START, HalfSeen, half_seen};
use crate::whatif::last_hour::{LastHourSeen, last_hour_seen};
use crate::whatif::monthly::is_monthly;
use crate::whatif::nights_seen::{NightSeen, night_seen};
use crate::whatif::own_part::{OwnPartSeen, own_part_seen};
use crate::whatif::pays::{PAYS_FROM, PaysSeen, pays_seen};
use crate::whatif::peaks::{GivenBack, PeaksSeen, closes_of, given_back, peaks_seen};
use crate::whatif::pin::{PIN_START, PinSeen, most_open_interest, pin_seen};
use crate::whatif::planned::{HourSeen, hours_seen};
use crate::whatif::played::PlayedDay;
use crate::whatif::priced_later::priced_later;
use crate::whatif::priced_seen::{MOST_DAYS_LEFT, PricedSeen, priced_seen};
use crate::whatif::reached::{ReachedSeen, reached_seen};
use crate::whatif::right_tool::{RightToolSeen, right_tool_seen};
use crate::whatif::rule::ChosenRule;
use crate::whatif::seen::{Seen, day_seen};
use crate::whatif::sharp_ends::{SharpSeen, sharp_seen, sharp_starts};
use crate::whatif::shock_timing::{TimingSeen, timing_seen};
use crate::whatif::small_seen::{SmallSeen, small_seen};
use crate::whatif::smiles::Smiles;
use crate::whatif::spot::Hours;
use crate::whatif::stacks::{StacksSeen, stacks_seen};
use crate::whatif::stays::{STAYS_FROM, StaysSeen, stays_seen};
use crate::whatif::straddle_band::{BAND_FROM, BandSeen, band_seen};
use crate::whatif::swap::{SwapSeen, swap_seen};
use crate::whatif::ten::{KeptPicture, TenSeen, ten_seen};
use crate::whatif::width::{WidthSeen, width_seen};

pub const READINGS: [usize; 4] = [90, 150, 210, 270];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Marks,
    Prices,
    PricesLater,
    Ten,
    Small,
    Cooling,
    Pin,
    Reached,
    Blind,
    Peaks,
    LastHalf,
    Stays,
    Stacks,
    Pays,
    Swap,
    RealDays,
    Given,
    GivenBetween,
    OwnPart,
    DaysBehind,
    Nights,
    RightTool,
    ShockTiming,
    EarlyStarts,
    SharpMoves,
    StraddleBand,
}

impl Part {
    pub const ALL: [Self; 18] = [
        Self::Marks,
        Self::Prices,
        Self::Ten,
        Self::Small,
        Self::Cooling,
        Self::Pin,
        Self::Reached,
        Self::Blind,
        Self::Peaks,
        Self::LastHalf,
        Self::Stays,
        Self::Stacks,
        Self::Pays,
        Self::Swap,
        Self::RealDays,
        Self::Given,
        Self::OwnPart,
        Self::DaysBehind,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Marks => "marks",
            Self::Prices => "prices",
            Self::PricesLater => "prices_later",
            Self::Ten => "ten",
            Self::Small => "small",
            Self::Cooling => "cooling",
            Self::Pin => "pin",
            Self::Reached => "reached",
            Self::Blind => "blind",
            Self::Peaks => "peaks",
            Self::LastHalf => "last_half",
            Self::Stays => "stays",
            Self::Stacks => "stacks",
            Self::Pays => "pays",
            Self::Swap => "swap",
            Self::RealDays => "real_days",
            Self::Given => "given",
            Self::GivenBetween => "given_between",
            Self::OwnPart => "own_part",
            Self::DaysBehind => "days_behind",
            Self::Nights => "nights",
            Self::RightTool => "right_tool",
            Self::ShockTiming => "shock_timing",
            Self::EarlyStarts => "early_starts",
            Self::SharpMoves => "sharp_moves",
            Self::StraddleBand => "straddle_band",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let by_name = [
            Self::Nights,
            Self::RightTool,
            Self::ShockTiming,
            Self::GivenBetween,
            Self::PricesLater,
            Self::EarlyStarts,
            Self::SharpMoves,
            Self::StraddleBand,
        ];
        let mut every = Self::ALL.into_iter().chain(by_name);
        every.find(|part| part.name() == name)
    }

    fn starts(self) -> Vec<usize> {
        match self {
            Self::Marks | Self::Prices | Self::Cooling => every_start(),
            Self::Ten => std::iter::once(DECIDES).chain(READINGS).collect(),
            Self::Small
            | Self::Reached
            | Self::Blind
            | Self::Stacks
            | Self::Swap
            | Self::OwnPart
            | Self::DaysBehind
            | Self::Nights
            | Self::RightTool
            | Self::ShockTiming
            | Self::PricesLater
            | Self::RealDays => {
                vec![DECIDES]
            }
            Self::EarlyStarts => BEFORE_THE_FIRST.to_vec(),
            Self::SharpMoves => sharp_starts(),
            Self::StraddleBand => vec![BAND_FROM],
            Self::Stays => STAYS_FROM.to_vec(),
            Self::Given => LEARNS_AT.to_vec(),
            Self::GivenBetween => BETWEEN.to_vec(),
            Self::Pin | Self::Peaks | Self::LastHalf | Self::Pays => vec![],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RealDaysSeen {
    pub breaks: BreaksSeen,
    pub last_hour: Option<LastHourSeen>,
    pub hours: Vec<HourSeen>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parts {
    pub seen: Option<Seen>,
    pub priced: Option<Result<PricedSeen, &'static str>>,
    pub priced_later: Option<Result<PricedSeen, &'static str>>,
    pub ten: Option<TenSeen>,
    pub small: Option<SmallSeen>,
    pub cooled: Option<CooledSeen>,
    pub pin: Option<PinSeen>,
    pub reached: Option<ReachedSeen>,
    pub blind: Option<BlindSeen>,
    pub peaks: Option<PeaksSeen>,
    pub last_half: Option<HalfSeen>,
    pub stays: Option<StaysSeen>,
    pub stacks: Option<StacksSeen>,
    pub pays: Option<PaysSeen>,
    pub swap: Option<SwapSeen>,
    pub width: Option<WidthSeen>,
    pub gap: Option<GapSeen>,
    pub real_days: Option<RealDaysSeen>,
    pub given: Vec<GivenSeen>,
    pub own_part: Option<OwnPartSeen>,
    pub days_behind: Option<DaysBehindSeen>,
    pub night: Option<Result<NightSeen, &'static str>>,
    pub right_tool: Option<RightToolSeen>,
    pub timing: Option<TimingSeen>,
    pub sharp: Option<SharpSeen>,
    pub band: Option<BandSeen>,
}

#[derive(Default)]
struct Day {
    kept: Option<KeptPicture>,
    smiles: Option<Smiles>,
}

impl Day {
    fn parts<D: PlayedDay>(
        &mut self,
        start: &Start<'_, D>,
        (asked, rule): (&[Part], &ChosenRule),
    ) -> Parts {
        let from = start.paths.from;
        let asks = |part: Part| asked.contains(&part) && part.starts().contains(&from);
        let mut parts = Parts::default();
        if [Part::Marks, Part::EarlyStarts].into_iter().any(asks) {
            parts.seen = day_seen(start);
        }
        if asks(Part::Prices) {
            let priced = priced_seen(start);
            parts.priced = priced.map(|priced| priced.map_err(|why| why.name()));
        }
        if asks(Part::PricesLater) {
            let later = priced_later(start);
            parts.priced_later = later.map(|priced| priced.map_err(|why| why.name()));
        }
        if asks(Part::Ten) {
            match &self.kept {
                None if from == DECIDES => self.kept = Some(KeptPicture::of(start)),
                None => {}
                Some(kept) => parts.ten = ten_seen(kept, start),
            }
        }
        if asks(Part::SharpMoves) {
            parts.sharp = sharp_seen(start);
        }
        if asks(Part::StraddleBand) {
            parts.band = band_seen(start);
        }
        if asks(Part::Reached) {
            parts.reached = reached_seen(start);
        }
        if asks(Part::Stays) {
            parts.stays = stays_seen(start);
        }
        if asks(Part::Stacks) {
            parts.stacks = stacks_seen(start);
        }
        if asks(Part::Swap) {
            parts.swap = swap_seen(start);
            parts.width = width_seen(start);
            parts.gap = Some(gap_seen(start));
        }
        if asks(Part::OwnPart) {
            parts.own_part = own_part_seen(start, |date| rule.for_day(date));
        }
        if asks(Part::DaysBehind) {
            parts.days_behind = days_behind(start);
        }
        if asks(Part::Blind) {
            parts.blind = blind_seen(start);
        }
        if [Part::Small, Part::Cooling, Part::ShockTiming]
            .into_iter()
            .any(asks)
        {
            let smiles = self.smiles.get_or_insert_with(|| start.read.smiles());
            if asks(Part::Small) {
                parts.small = small_seen(start, smiles).ok();
            }
            if asks(Part::Cooling) {
                parts.cooled = cooled_seen(start, smiles);
            }
            if asks(Part::ShockTiming) {
                parts.timing = timing_seen(start, smiles);
            }
        }
        parts
    }
}

pub fn parts_of(
    judging: &Judging<'_>,
    day: &CandleReplayDay,
    (form, asked): (Form, &[Part]),
) -> Vec<Answered<Parts>> {
    let mut starts: Vec<usize> = asked.iter().flat_map(|part| part.starts()).collect();
    starts.sort_unstable();
    starts.dedup();
    let (mut held, mut learnt) = (Day::default(), LearntOf::new());
    let settles_today = day.expiry() == Some(PlayedDay::date(day));
    let index = judging.around.known.index;
    let is_monthly = is_monthly(index, PlayedDay::date(day)) == Some(true);
    let kind = match (settles_today, is_monthly) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    };
    let mut found = judging.on(day, (&[form], &starts), |start| {
        let mut parts = held.parts(start, (asked, judging.rule));
        if asked.contains(&Part::RealDays) && start.paths.from == DECIDES {
            parts.real_days = WholeDays::of(start).map(|days| RealDaysSeen {
                breaks: breaks_seen(start.known.date(), &days),
                last_hour: last_hour_seen(start.known.date(), &days, kind),
                hours: hours_seen(start, &days, judging.planned),
            });
        }
        if asked.contains(&Part::Nights) && start.paths.from == DECIDES {
            parts.night = night_seen(start, judging.dice);
        }
        if asked.contains(&Part::RightTool) && start.paths.from == DECIDES {
            parts.right_tool = right_tool_seen(start, judging.dice);
        }
        let given = [Part::Given, Part::GivenBetween];
        let is_given = |part: &Part| part.starts().contains(&start.paths.from);
        if given
            .iter()
            .any(|part| asked.contains(part) && is_given(part))
        {
            parts.given = given_seen(start, judging.movers, &mut learnt);
        }
        parts
    });
    if asked.contains(&Part::LastHalf) && settles_today && is_monthly {
        found.extend(judging.on(day, (&[form], &[HALF_START]), |start| Parts {
            last_half: half_seen(start),
            ..Parts::default()
        }));
    }
    if asked.contains(&Part::Pays) && settles_today {
        found.extend(judging.on(day, (&[form], &PAYS_FROM), |start| Parts {
            pays: pays_seen(start),
            ..Parts::default()
        }));
    }
    if asked.contains(&Part::Pin) && settles_today {
        found.extend(judging.on(day, (&[form], &[PIN_START]), |start| {
            let strike = most_open_interest(day, start.known.second());
            Parts {
                pin: strike.and_then(|strike| pin_seen(start, strike)),
                ..Parts::default()
            }
        }));
    }
    if asked.contains(&Part::Peaks) {
        let again = peak_start(judging, day);
        found.extend(again.into_iter().flat_map(|again| {
            judging.on(day, (&[form], &[again.start]), |start| Parts {
                peaks: peaks_seen(start, again).ok(),
                ..Parts::default()
            })
        }));
    }
    found
}

fn peak_start(judging: &Judging<'_>, day: &CandleReplayDay) -> Option<GivenBack> {
    let (known, date) = (judging.around.known, PlayedDay::date(day));
    let expiry = day.expiry()?;
    let days = known.trading.going_on(expiry).through(date, expiry)?.len() - 1;
    let hours = Hours::of(known.sessions, known.index, date)?;
    let near = days <= MOST_DAYS_LEFT;
    near.then(|| given_back(&closes_of(day, hours), days))?
}
