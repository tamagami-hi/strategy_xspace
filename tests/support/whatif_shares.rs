use super::whatif_world::{FIRST, OPENS_AT, World, levels, rule};
use serde_json::json;
use ssp_core::results::json::write_json;
use ssp_core::results::table::write_table;
use ssp_core::whatif::answered::Method;
use ssp_core::whatif::behind::Form;
use ssp_core::whatif::shares::{BANKS, MoverMinute};
use std::fs;
use time::Date;

pub const DRAWN_BY: Form = Form {
    every_day: true,
    whole: true,
    ..Form::plain(120)
};
pub const TESTED: [usize; 2] = [270, 300];
const WEIGHTS: &str = "date,symbol,weight_percent,source\n\
    2025-09-01,HDFCBANK,12,a list\n\
    2025-09-01,RELIANCE,8,a list\n\
    2025-09-01,ICICIBANK,6,a list\n\
    2026-03-02,HDFCBANK,10,a list\n\
    2026-03-02,RELIANCE,9,a list\n\
    2026-03-02,ICICIBANK,5,a list\n";
const LATER: &str = "2026-03-02";
const MOVERS: [(&str, [f64; 2], f64); 4] = [
    ("HDFCBANK", [0.12, 0.10], 1.3),
    ("ICICIBANK", [0.06, 0.05], 0.8),
    ("RELIANCE", [0.08, 0.09], 0.0),
    (BANKS, [0.18, 0.15], 1.1),
];

fn rows(dates: &[Date], (weights, times): ([f64; 2], f64)) -> Vec<MoverMinute> {
    let of = |date: &Date| {
        let its_own = levels(date.next_day().unwrap());
        let weight = weights[usize::from(date.to_string().as_str() > LATER)];
        let index = levels(*date).into_iter().zip(its_own);
        let minutes = (555_u16..).zip(index).take(376);
        let date = *date;
        minutes.map(move |(minute, (index, own))| {
            let log = |level: i64| (level as f64 / OPENS_AT as f64).ln();
            MoverMinute {
                date,
                minute,
                weight: Some(weight),
                level: (times > 0.0).then(|| 100.0 * (times * log(index) + 0.5 * log(own)).exp()),
            }
        })
    };
    let listed = dates.iter().filter(|date| **date > FIRST);
    listed.flat_map(of).collect()
}

pub fn write_shares(world: &World, dates: &[Date]) {
    let folder = world.folder().join("shares");
    fs::create_dir_all(&folder).unwrap();
    let names = MOVERS.map(|(name, _, _)| name);
    for (name, weights, times) in MOVERS {
        let file = folder.join(format!("{name}.parquet"));
        write_table(&file, &rows(dates, (weights, times))).unwrap();
    }
    let told = json!({ "movers": names }).to_string();
    fs::write(folder.join("shares.json"), told).unwrap();
    fs::write(folder.join("weights.csv"), WEIGHTS).unwrap();
}

pub fn write_offered(world: &World, [shares, banks]: [&[usize]; 2]) {
    let offered = json!({
        "underlying": "NIFTY",
        "method": Method::of(&rule(&[2025, 2026]), DRAWN_BY),
        "rule_sha256": "a1",
        "days": 1_402,
        "tested": TESTED,
        "shares": shares,
        "banks": banks,
    });
    write_json(&world.folder().join("shares/offered.json"), &offered).unwrap();
}
