use crate::admin_rows::read_admin_rows;
use crate::replay::whatif::added::AddedLine;
use crate::replay::whatif::engine::{Of, base, charts, with_its_line};
use crate::replay::whatif::installed::{Folders, Installed, Rows};
use crate::replay::whatif::live_world::{nifty, recorded_on};
use crate::replay::whatif::shelf::Setting;
use ssp_core::archive::layout::parse_date;
use ssp_core::clock::unix_second;
use ssp_core::live::candles::RunningCandles;
use ssp_core::whatif::picture::at_the_money;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use time::macros::time;

const MINUTES: [u64; 6] = [31, 61, 165, 285, 345, 372];

fn named(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

fn held_mib(of: &str) -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let mut line = status.lines().filter(|line| line.starts_with(of));
    let kib = line.next().unwrap().split_whitespace().nth(1).unwrap();
    kib.parse::<u64>().unwrap() / 1_024
}

fn timed<T>(name: &str, work: impl FnOnce() -> T) -> T {
    let began = Instant::now();
    let done = work();
    let millis = began.elapsed().as_millis();
    println!("{name}: {millis} ms, {} MiB held", held_mib("VmRSS"));
    done
}

fn in_view(strike: i64) -> [Vec<Of>; 3] {
    let near = |steps: i64| strike + steps * 5_000;
    let eight = [-1, 0, 1].map(|at| [Of::Call(near(at)), Of::Put(near(at))]);
    let eight = eight.concat().into_iter();
    [
        vec![Of::Spot, Of::AtmStraddle],
        eight.chain([Of::AtmIv, Of::FuturesGap]).collect(),
        (2..10).map(|at| Of::Straddle(near(at))).collect(),
    ]
}

#[test]
#[ignore = "it measures a real day: SSP_TIMING_WHATIF, _CANDLES, _ARCHIVE, _ADMIN and _DAY name it"]
fn a_real_day_s_minutes_are_drawn_and_their_time_and_memory_are_told() {
    let folder = |name: &str| PathBuf::from(named(name));
    let admin = read_admin_rows(&folder("SSP_TIMING_ADMIN")).unwrap();
    let rows = Rows {
        sessions: admin.sessions,
        rates: admin.rates,
        holidays: admin.holidays,
        events: Vec::new(),
    };
    let folders = Folders {
        whatif: folder("SSP_TIMING_WHATIF"),
        candles: folder("SSP_TIMING_CANDLES"),
    };
    let date = parse_date(&named("SSP_TIMING_DAY")).unwrap();
    let open = unix_second(date, time!(9:15));
    let hours = (date, open, unix_second(date, time!(15:45)));
    let archive = folder("SSP_TIMING_ARCHIVE");
    let installed = Installed::read(&folders, &rows);
    let installed = timed("the rule and its table", || installed.unwrap());
    let days = timed("the recorder's file", || recorded_on(&archive, hours));
    let expiry = days[0].of().expiry;
    let start = timed("the start", || installed.start(&rows, date, expiry));
    let start = Arc::new(start.unwrap());
    let mut candles = RunningCandles::default();
    for minute in MINUTES {
        let ends = open + minute * 60;
        let newest = days.iter().find(|day| day.newest() == Some(ends));
        let Some(day) = newest else {
            println!("-- minute {minute} is not held");
            continue;
        };
        println!("-- minute {minute}, {} held", day.minutes().count());
        let whole = timed("the candles", || candles.day(day, u64::MAX));
        println!("the candles hold {} KiB", whole.heap_bytes() / 1_024);
        let known = timed("the minute as it is known", || start.known(day, ends));
        let known = match known {
            Ok(known) => Arc::new(known),
            Err(why) => {
                println!("refused: {why}");
                continue;
            }
        };
        let strike = (at_the_money(&known).unwrap() * 100.0).round() as i64;
        let drawn = timed("the paths", || base(&installed, (&start, 417), known));
        let mut setting = Setting {
            number: 1,
            seed: 417,
            line: None,
            start: Arc::clone(&start),
        };
        let picture = with_its_line(&installed, &setting, Arc::new(drawn.unwrap()));
        for asked in in_view(strike) {
            let name = format!("{} charts", asked.len());
            timed(&name, || charts(&installed, &setting, &picture, &asked));
        }
        setting.line = Some(AddedLine::Move { percent: 0.3 });
        let stands = Arc::clone(&picture.base);
        let added = timed("a line", || with_its_line(&installed, &setting, stands));
        let [first, ..] = in_view(strike);
        timed("its charts", || {
            charts(&installed, &setting, &added, &first)
        });
    }
    println!("at most {} MiB, {}", held_mib("VmHWM"), nifty().name());
}
