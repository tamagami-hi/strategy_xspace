use super::whatif_files::Made;
use super::whatif_world::{DAY, FIRST, World, dates_between, ends_on, levels, rule};
use time::Date;
use time::macros::date;

pub const RUNNING: Date = date!(2026 - 12 - 28);
pub const RUNNING_EXPIRY: Date = date!(2026 - 12 - 29);
pub const LATER: [(Date, Date); 5] = [
    (RUNNING, RUNNING_EXPIRY),
    (RUNNING_EXPIRY, RUNNING_EXPIRY),
    (date!(2026 - 12 - 30), date!(2027 - 01 - 05)),
    (date!(2026 - 12 - 31), date!(2027 - 01 - 05)),
    (date!(2027 - 01 - 04), date!(2027 - 01 - 05)),
];
const SHUT_FROM: Date = date!(2026 - 09 - 01);
const LENT_FROM: Date = date!(2026 - 12 - 18);
const EARLIEST: Date = date!(2022 - 10 - 03);

pub fn ends(minute: u64) -> u64 {
    ends_on(DAY, minute)
}

fn past_of(dates: &[Date]) -> Vec<Date> {
    let is_past = |date: &&Date| match date.year() {
        2022 | 2023 => true,
        _ => (FIRST..SHUT_FROM).contains(*date),
    };
    dates.iter().filter(is_past).copied().collect()
}

impl World {
    pub fn running(date: Date, expiry: Date) -> Self {
        let before = dates_between(EARLIEST, date.previous_day().unwrap());
        let past = past_of(&before);
        let world = Self::held(&before, &past);
        Made::of(&levels(date)).write_seconds_of((date, expiry), &world.archive());
        world
    }

    pub fn after_the_lock() -> Self {
        let dates = dates_between(EARLIEST, LATER[LATER.len() - 1].0);
        let world = Self::held(&dates, &past_of(&dates));
        let folders = [
            world.candles().join("1MIN/CHAIN/NSE/NIFTY/2026"),
            world.archive().join("INDICES/NIFTY"),
        ];
        for folder in folders {
            std::fs::create_dir_all(&folder).unwrap();
            let locked = dates.iter();
            let locked = locked.filter(|date| (LENT_FROM..RUNNING).contains(*date));
            for date in locked {
                let file = folder.join(format!("{date}.bin.zst"));
                std::fs::write(file, b"no option of this day is ever read").unwrap();
            }
        }
        for day in LATER {
            let levels = levels(day.0);
            let made = Made::of(&levels);
            made.write_chain_of(day, &world.candles());
            made.write_seconds_of(day, &world.archive());
        }
        rule(&[2025, 2026, 2027]).write(&world.rule()).unwrap();
        world
    }
}
