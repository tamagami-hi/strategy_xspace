use super::*;
use crate::whatif::behind::tests::{Played, RULE};
use crate::whatif::picture::tests::{DICE, drawn};

#[test]
fn the_report_says_that_it_is_not_tested_and_holds_every_minute_and_what_came() {
    let (play, known, behind, picture) = drawn(1);
    let timed = play.world.timed(play.today.day);
    let day = Played {
        made: &play.today,
        timed: &timed,
    };
    let told = Told {
        known: &known,
        behind: &behind,
        dialled: &RULE,
        picture: &picture,
        day: &day,
    };
    let report = told.json();
    assert_eq!(report["status"], json!("not tested yet"));
    let named = [&report["minute"], &report["days_left"], &report["paths"]];
    assert_eq!(named, [&json!("10:15"), &json!(1), &json!(DICE.paths)]);
    let form = json!({"run_minutes": 120, "remembers": true, "one_size": false,
        "every_day": false, "like": false, "whole": false, "like_smile": false, "own_clock": false, "like_morning": false,
        "chosen": false});
    assert_eq!(
        (&report["form"], &report["past_days_left_out"]),
        (&form, &json!({}))
    );
    assert_eq!(report["index_minutes_missing"], json!(0));
    assert_eq!(report["not_in_it"].as_array().unwrap().len(), 2);
    let minutes = report["minutes"].as_array().unwrap();
    assert_eq!((&minutes[0], minutes.len()), (&json!("10:15"), 316));
    assert_eq!(minutes.last().unwrap(), &json!("15:30"));
    let runs = report["runs"].as_array().unwrap();
    assert_eq!(runs[0]["from"], json!("10:15"));
    assert_eq!(runs.last().unwrap()["to"], json!("15:30"));
    let lines = report["lines"].as_array().unwrap();
    let names: Vec<&Value> = lines.iter().map(|line| &line["name"]).collect();
    assert_eq!(names, ["lower", "normal", "upper"]);
    for line in lines {
        let levels = line["index"].as_array().unwrap();
        assert_eq!(levels.len(), 316);
        assert_eq!(line["table"]["close"], levels[315]);
        assert_eq!(line["straddle"]["start"], lines[0]["straddle"]["start"]);
    }
    let turns = &report["days_that_turn"];
    assert_eq!(turns["until"], json!("15:15"));
    let down = &turns["on_the_paths"]["down_and_up"];
    assert_eq!(down["of"], json!(DICE.paths));
    assert_eq!(down["turned"], down["by_leg_and_way_back"]["0.75"]["0.75"]);
    let came = report["what_came"].as_array().unwrap();
    let close = play.today.logs[375].exp();
    assert!((came[315].as_f64().unwrap() - close).abs() < 0.01);
    let options = report["options"].as_array().unwrap();
    assert_eq!(options.len(), 6);
    for option in options {
        for name in ["lower", "middle", "upper", "mean"] {
            assert_eq!(option[name].as_array().unwrap().len(), 316);
        }
        let later = option["what_came"].as_object().unwrap();
        let marks: Vec<&String> = later.keys().collect();
        assert_eq!(marks, ["10:30", "11:15", "15:30"]);
        let along = &option["along_the_lines"]["normal"];
        assert_eq!(along[0], option["lower"][0]);
    }
    let none = json!({"paths": 0, "from": null});
    assert_eq!((&report["halted"], &report["missing"]), (&none, &json!({})));
}

#[test]
fn what_a_halt_leaves_unknown_and_turns_not_counted_have_their_reason() {
    let (play, known, behind, mut picture) = drawn(1);
    let timed = play.world.timed(play.today.day);
    let day = Played {
        made: &play.today,
        timed: &timed,
    };
    picture.paths.halted = 25;
    picture.options[1].priced.unpriced = 2;
    picture.edges.lower[40..].fill(f32::NAN);
    picture.turns = Err(crate::whatif::turns::NotCounted::TooLate);
    let told = Told {
        known: &known,
        behind: &behind,
        dialled: &RULE,
        picture: &picture,
        day: &day,
    };
    let report = told.json();
    let missing = json!({
        "days_that_turn": "too_late",
        "index_among_the_paths": "halted",
    });
    assert_eq!(
        (&report["missing"], &report["days_that_turn"]),
        (&missing, &json!(null))
    );
    assert_eq!(report["halted"]["paths"], json!(25));
    let mean = |at: usize| &report["options"][at]["missing"]["mean"];
    let reasons = [&json!("halted"), &json!("a_path_without_a_price")];
    assert_eq!([mean(0), mean(1)], reasons);
    assert!(told.text().contains("Trading halts on 25 of the paths."));
}
