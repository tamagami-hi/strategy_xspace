use super::*;
use crate::whatif::behind::tests::RULE;
use crate::whatif::handed::{CALL, Handed, LATER, PUT};
use crate::whatif::picture::picture;
use crate::whatif::picture::tests::DICE;

fn told(day: &Handed) -> (Value, String) {
    day.played(LATER, |played, known, behind| {
        let how = (DICE, &[CALL, PUT][..], 1);
        let picture = picture(known, behind, &RULE, how).unwrap();
        let told = Told {
            known,
            behind,
            dialled: &RULE,
            picture: &picture,
            day: played,
        };
        (told.json(), told.text())
    })
}

#[test]
fn a_look_shows_the_peak_of_every_option_and_of_the_straddle() {
    let day = Handed::fell(1).with(88, PUT, 451.25);
    let (json, text) = told(&day);
    let peak = day.peak(LATER, &[PUT]).unwrap();
    let options = json["options"].as_array().unwrap();
    assert_eq!(options[1]["peak"], peak.untested());
    assert_eq!(options[1]["peak"]["highest"]["paise"], json!(45_125));
    let none = json!({"missing": {"peak": "no_fast_move"}});
    assert_eq!(options[0]["peak"], none);
    let strike = json["at_the_money"].as_f64().unwrap();
    let legs = [Side::Call, Side::Put].map(|side| Contract { side, strike });
    let straddle = day.peak(LATER, &legs).unwrap();
    assert_eq!(json["peak_of_the_straddle"], straddle.untested());
    let row = text
        .lines()
        .find(|line| line.starts_with("25000 put, fall 10:15"));
    let cells: Vec<&str> = row.unwrap().split_whitespace().skip(4).collect();
    let (again, went) = (peak.again.unwrap(), peak.went.unwrap());
    let shown = |paise: i64| format!("{:.2}", paise as f64 / 100.0);
    let expected = [
        "451.25".to_string(),
        "10:43".to_string(),
        "24720.00".to_string(),
        shown(again.level_paise),
        shown(again.still_paise),
        shown(went.index_paise),
        shown(went.time_paise),
        shown(went.cooled_paise),
    ];
    assert_eq!(cells, expected);
    assert!(text.contains(" straddle, fall 10:15"), "{text}");
    assert!(!text.contains("25000 call, rise"), "{text}");
    assert!(!text.contains("25000 call, fall"), "{text}");
}

#[test]
fn a_look_at_a_day_without_a_fast_move_says_so() {
    let calm = Handed::of(1, |_| 25_000.0, |_| 0.0085);
    let (json, text) = told(&calm);
    let none = json!({"missing": {"peak": "no_fast_move"}});
    assert_eq!(json["peak_of_the_straddle"], none);
    assert!(text.contains("No option here has a peak: no fast move so far."));
}
