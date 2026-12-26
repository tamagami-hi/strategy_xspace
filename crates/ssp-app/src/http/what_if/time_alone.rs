use super::line::{REAL, Read};
use super::picture::{ADDED, in_steps};
use super::{NOT_BUILT_YET, added_line};
use crate::replay::grid::MILLIS;
use serde_json::{Map, Value, json};
use ssp_core::whatif::price::Contract;
use ssp_core::whatif::spot::{Hours, MINUTE};
use ssp_core::whatif::steps::Steps;
use ssp_core::whatif::why::Parts;

const SOON: [u64; 2] = [15, 60];
const AN_HOUR: u64 = 60 * MINUTE;
const THREE_O_CLOCK: u64 = 345 * MINUTE;
const AFTER_THE_OPENING: u64 = 5 * MINUTE;
const LONGEST_MEASURED: u64 = 135;
const LEAST_PREMIUM: i64 = 5;

struct Horizon {
    by: &'static str,
    second: u64,
}

fn next_opening(read: &Read<'_>) -> Option<u64> {
    let (start, ground) = (&read.shown.setting.start, &read.installed.ground);
    let next = start.trading.after(read.known.date())?;
    Some(Hours::of(ground.sessions(), ground.index(), next)?.open)
}

pub(super) fn an_hour_of_trading_after(read: &Read<'_>, second: u64) -> Option<u64> {
    let (close, later) = (read.known.hours().close, second + AN_HOUR);
    match read.known.day().days_left {
        0 => Some(later),
        _ if later <= close => Some(later),
        _ => Some(next_opening(read)? + later - close.max(second)),
    }
}

fn horizons(read: &Read<'_>, steps: &Steps<'_>) -> Vec<Horizon> {
    let (known, now) = (read.known, read.known.second());
    let (hours, settles) = (known.hours(), steps.behind.settles());
    let is_expiry = known.day().days_left == 0;
    let last = if is_expiry { settles } else { hours.close };
    let soon = SOON.map(|minutes| ("minutes", now + minutes * MINUTE));
    let three = ("three", hours.open + THREE_O_CLOCK);
    let today = soon.into_iter().chain([three]);
    let today = today.filter(|(_, second)| *second > now && *second < last);
    let morning = next_opening(read);
    let morning = morning.map(|opens| ("next_morning", opens + AFTER_THE_OPENING));
    let end = ("expiry", settles);
    let rest = match is_expiry {
        true => vec![end],
        false => std::iter::once(("close", last))
            .chain(morning.filter(|(_, second)| *second < settles))
            .chain([end])
            .collect(),
    };
    let all = today.chain(rest);
    all.map(|(by, second)| Horizon { by, second }).collect()
}

fn makes_good(
    steps: &Steps<'_>,
    legs: &[Contract],
    horizons: &[Horizon],
    missing: &mut Map<String, Value>,
) -> Vec<Value> {
    let [contract] = legs else {
        missing.insert("makes_good".to_string(), json!(NOT_BUILT_YET));
        return Vec::new();
    };
    let now = steps.known.second();
    let each = horizons.iter().map(|to| {
        let minutes = (to.second - now) / MINUTE;
        let found = (minutes <= LONGEST_MEASURED).then(|| steps.makes_good(*contract, minutes));
        let [up, down] = match &found {
            None => {
                let name = format!("makes_good.{}", to.by);
                missing.insert(name, json!("not_measured_so_far_ahead"));
                [None, None]
            }
            Some(makes) => {
                for (name, found) in [("up", makes.up), ("down", makes.down)] {
                    if found.is_none() {
                        missing.insert(format!("makes_good.{name}"), json!("no_such_move"));
                    }
                }
                [makes.up, makes.down]
            }
        };
        json!({
            "by": to.by,
            "by_ts": to.second * MILLIS,
            "up_paise": up.map(in_steps),
            "down_paise": down.map(in_steps),
        })
    });
    each.collect()
}

fn part_so_far(parts: &[Option<Parts>]) -> Option<i64> {
    let told = parts.last().copied().flatten();
    told.map(|parts| -parts.time)
}

pub(super) fn time_alone(read: &Read<'_>, steps: &Steps<'_>, legs: &[Contract]) -> Value {
    let price = read.lines[0].price(legs, 0);
    let taken = |second: u64| {
        let each = legs.iter().map(|leg| steps.takes(*leg, second));
        each.sum::<Option<f64>>().map(in_steps)
    };
    let premiums = legs.iter().map(|leg| steps.premium(*leg));
    let worth = premiums.map(|premium| premium.map(|premium| premium.worth));
    let worth = worth.sum::<Option<f64>>().map(in_steps);
    let horizons = horizons(read, steps);
    let takes = horizons
        .iter()
        .map(|to| json!({"by": to.by, "by_ts": to.second * MILLIS, "paise": taken(to.second)}));
    let takes: Vec<Value> = takes.collect();
    let now = read.known.second();
    let still = (0..read.picture.paths.minutes() as u64).map(|minute| match minute {
        0 => price,
        minute => {
            let left = price? - taken(now + minute * MINUTE)?;
            Some(left.max(LEAST_PREMIUM))
        }
    });
    let mut missing = Map::from_iter([("trusted".to_string(), json!("not_judged_yet"))]);
    let real = match &read.real.there {
        Ok(there) => part_so_far(&there.why),
        Err(reason) => {
            missing.insert("part_so_far.real".to_string(), json!(reason));
            None
        }
    };
    if let Some(reason) = added_line(read.picture) {
        missing.insert("part_so_far.added".to_string(), json!(reason));
    }
    let good = makes_good(steps, legs, &horizons, &mut missing);
    let so_far = read.lines.iter().map(|line| {
        let part = part_so_far(&line.why(legs, read.minute));
        (line.name.to_string(), json!(part))
    });
    let others = [(ADDED, None), (REAL, real)];
    let others = others.map(|(name, part)| (name.to_string(), json!(part)));
    let so_far = others.into_iter().chain(so_far);
    json!({
        "ts": now * MILLIS,
        "price_paise": price,
        "worth_now_paise": worth,
        "time_value_paise": price.zip(worth).map(|(price, worth)| price - worth),
        "takes": takes,
        "makes_good": good,
        "if_nothing_moves": still.collect::<Vec<Option<i64>>>(),
        "part_so_far": so_far.collect::<Map<String, Value>>(),
        "trusted": null,
        "missing": missing,
    })
}
