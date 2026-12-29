use super::*;
use crate::check_whatif::tests::{COMMIT, Place, ran, what_if};
use crate::check_whatif_redraw::tests::{Ready, copy};
use crate::cli_whatif::{Folders, WhatIfArgs};
use crate::cli_whatif_drawn::PathsArgs;
use ssp_core::whatif::answered::Method;
use ssp_core::whatif::offered::Offered;
use ssp_core::whatif::parts::Part;
use std::fs;
use std::path::PathBuf;
use time::macros::date;

#[path = "../core/whatif/shares_lent.rs"]
pub(crate) mod lent;

const WEIGHTS: &str = "date,symbol,weight_percent,source\n\
    2020-11-27,RELIANCE,11.5,a list\n\
    2020-11-27,HDFCBANK,9.5,a list\n\
    2020-11-27,TCS,5,\"a list, by hand\"\n";
const MEMBERS: &str = "symbol,company,from_date,to_date,server_symbol,note\n\
    HDFCBANK,\"A bank, Ltd\",2019-01-01,,M&M,\n\
    TCS,A company,2019-01-01,,,\n";

fn fixtures() -> PathBuf {
    what_if().parent().unwrap().to_path_buf()
}

fn written(place: &Place) -> (u8, Value) {
    let candles = place.path("candles");
    copy(&what_if(), &candles);
    let dates = [
        date!(2020 - 12 - 29),
        date!(2020 - 12 - 30),
        date!(2020 - 12 - 31),
    ];
    lent::lend_shares(&fixtures().join("YEAR"), &candles, &dates);
    fs::write(place.path("weights.csv"), WEIGHTS).unwrap();
    fs::write(place.path("members.csv"), MEMBERS).unwrap();
    ran(&WhatIfArgs::Shares(SharesArgs {
        folders: Folders {
            candles,
            ..place.folders("shares", 2)
        },
        weights: place.path("weights.csv"),
        members: place.path("members.csv"),
    }))
}

#[test]
fn a_small_file_a_mover_is_written_with_what_it_was_made_from_and_read_back() {
    let ready = Ready::new();
    let (code, said) = written(&ready.place);
    assert_eq!(code, 0, "{said}");
    let files = ["HDFCBANK", "RELIANCE", "TCS", "banks"].map(|name| format!("{name}.parquet"));
    let listed = ready.place.listed("shares");
    assert_eq!((&listed[..4], &listed[4][..]), (&files[..], TOLD));
    let report = ready.place.json("shares/shares.json");
    assert_eq!(report["left_out"][0]["days"], json!(4), "{report}");
    assert_eq!(
        (&report["commit"], &report["days"]),
        (&json!(COMMIT), &json!(3))
    );
    assert_eq!(report["lists"], json!(["2020-11-27"]));
    for (mover, whole) in [("HDFCBANK", 0), ("TCS", 3), ("banks", 0)] {
        assert_eq!(report["each"][mover]["days_with_every_price"], json!(whole));
        assert_eq!(report["each"][mover]["days_with_a_weight"], json!(3));
    }
    let asked = PathsArgs {
        folders: Folders {
            candles: ready.place.path("candles"),
            ..ready.place.folders("paths", 1)
        },
        past: ready.place.path("past_minutes"),
        rule: ready.place.path("chosen/rule.json"),
        days: vec![date!(2021 - 01 - 06), date!(2021 - 01 - 07)],
        parts: vec![Part::Given, Part::GivenBetween],
        variant: None,
        paths: 100,
        seed: 1,
        exam: None,
        events: None,
        shares: Some(ready.place.path("shares")),
    };
    let (code, said) = ran(&WhatIfArgs::Paths(asked));
    assert_eq!(code, 0, "{said}");
    let judged = ready.place.json("paths/paths.json");
    let starts = &judged["what_if_a_share_moves"]["starts"];
    let first = &starts["30"]["the_heaviest"];
    assert_eq!(first["refused"], json!({"no_prices": 2}), "{starts}");
    let later = &judged["what_if_a_share_moves_half_an_hour_later"]["starts"];
    let asked = |starts: &Value| {
        starts
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(asked(starts), ["150", "210", "270", "30", "90"]);
    assert_eq!(asked(later), ["120", "180", "240", "300", "60"]);
    let told = &later["120"]["the_heaviest"]["refused"];
    assert_eq!(told, &json!({"no_prices": 2}), "{later}");
    let offered = ready.place.json("paths/offered.json");
    let method: Method = serde_json::from_value(offered["method"].clone()).unwrap();
    let read = Offered::read(&ready.place.path("paths"), Index::Nifty, method);
    let read = read.unwrap().unwrap();
    assert_eq!(json!(read.tested), offered["tested"], "{offered}");
    let table = PastTable::default();
    let (movers, sha256) = read_movers(&ready.place.path("shares"), &table).unwrap();
    assert_eq!((movers.len(), sha256.len()), (4, 64));
    assert_eq!(judged["shares_sha256"], json!(sha256));
    let date = date!(2020 - 12 - 30);
    assert_eq!(movers[1].weight(date), Some(0.115));
    let moved = |at: usize| movers[at].moved(date, (90, 150));
    assert!(moved(0).is_some() && moved(0) == moved(3));
    fs::remove_file(ready.place.path("shares/TCS.parquet")).unwrap();
    let gone = read_movers(&ready.place.path("shares"), &table).unwrap_err();
    assert!(gone.contains("TCS.parquet"), "{gone}");
}

#[test]
fn a_list_that_cannot_be_read_is_refused_by_its_file() {
    let place = Place::new();
    let file = place.path("weights.csv");
    fs::write(&file, WEIGHTS.replace("2020-11-27,TCS", "27/11/2020,TCS")).unwrap();
    assert!(
        lists(&file)
            .unwrap_err()
            .contains("weights.csv: 27/11/2020")
    );
    fs::write(&file, "date,symbol\n2020-11-27,TCS\n").unwrap();
    assert!(lists(&file).unwrap_err().contains("weight_percent"));
}
