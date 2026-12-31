use super::*;
use crate::whatif::behind::tests::RULE;
use crate::whatif::between::tests::ByMinutes;
use crate::whatif::handed::{CALL, Handed, LATER, PUT};
use crate::whatif::here::tests::here;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 02 - 04);

fn read(lines: &[&str]) -> Result<Vec<Case>, String> {
    let lines = std::iter::once(HEAD).chain(lines.iter().copied());
    Case::all(&lines.map(|line| format!("{line}\n")).collect::<String>())
}

fn case(asked: Asked, wanted: f64) -> Case {
    Case {
        date: DAY,
        second: 0,
        asked,
        strike: PUT.strike,
        wanted,
        seen: None,
        came: [None; CAME],
    }
}

fn answer(day: &Handed, minute: usize, case: &Case) -> Told {
    day.played(minute, |_, known, behind| {
        let case = Case {
            second: known.second(),
            ..case.clone()
        };
        case.told((known, behind), &RULE)
    })
}

fn at_once(ago: Option<u64>) -> f64 {
    let told = Handed::fell(1).played(LATER, |_, known, behind| {
        let case = Case {
            second: known.second(),
            seen: ago.map(|ago| known.second() - ago * MINUTE),
            ..case(Asked::Put, 420.0)
        };
        case.told((known, behind), &ByMinutes)
    });
    told.levels[0][0].unwrap().unwrap()
}

#[test]
fn a_case_is_a_day_a_minute_an_option_and_a_wanted_price() {
    let found = read(&[
        "2026-02-04,10:30,straddle,25000,310.55,09:48,24810.2,,24790",
        "",
        "2026-02-04,11:00,put,24600,80,,,,",
    ]);
    let [both, put] = found.unwrap().try_into().unwrap();
    let at = |time| unix_second(DAY, time);
    assert_eq!(both.legs(), [CALL, PUT]);
    assert_eq!((both.date, both.second), (DAY, at(time!(10:30))));
    assert_eq!((both.wanted, both.seen), (310.55, Some(at(time!(9:48)))));
    assert_eq!(both.came, [Some(24_810.2), None, Some(24_790.0)]);
    let far = Contract {
        strike: 24_600.0,
        ..PUT
    };
    assert_eq!(
        (put.legs(), put.seen, put.came),
        (vec![far], None, [None; 3])
    );
}

#[test]
fn a_line_that_is_no_case_is_named_and_nothing_is_answered() {
    for line in [
        "2026-02-04,10:30,put,25000,310.55,09:48,24810.2,",
        "2026-02-04,10:30,both,25000,310.55,,,,",
        "2026-02-04,10:30,put,25000,,,,,",
        "2026-02-04,10:30,put,25000,-3,,,,",
        "2026-02-04,10:30,put,25000,3,10:31,,,",
        "2026-02-30,10:30,put,25000,3,,,,",
        "2026-02-04,10:30,put,25000,3,,,,,",
    ] {
        let why = read(&["2026-02-04,11:00,put,24600,80,,,,", line]).unwrap_err();
        assert!(why.starts_with("line 3 is no case"), "{line}: {why}");
    }
    assert!(Case::all("date,minute\n").unwrap_err().contains(HEAD));
}

#[test]
fn it_is_told_each_level_on_the_side_that_lifts_it_and_the_row_of_now_by_the_minutes_since() {
    let day = Handed::fell(1);
    let asked = case(Asked::Put, 420.0);
    let told = answer(&day, LATER, &asked);
    assert_eq!(told.days_left, 1);
    let levels = told.levels.map(|[below, above]| {
        assert_eq!(above, None);
        below.unwrap().unwrap()
    });
    assert!(
        levels.windows(2).skip(1).all(|two| two[1] < two[0]),
        "{levels:?}"
    );
    assert_eq!(at_once(None), at_once(Some(15)));
    assert_ne!(at_once(None), at_once(Some(40)));
}

#[test]
fn a_level_that_came_is_priced_by_the_rule_and_the_needed_level_gives_the_wanted_price() {
    let day = Handed::fell(1);
    let mut asked = case(Asked::Straddle, 700.0);
    let told = answer(&day, LATER, &asked);
    let below = |at: usize| told.levels[at][0].unwrap().unwrap();
    asked.came = [Some(below(1)), None, Some(below(3))];
    let again = answer(&day, LATER, &asked);
    let price = |at: usize| again.came[at].unwrap().unwrap();
    assert!((price(0) - 700.0).abs() < 1e-6 && (price(2) - 700.0).abs() < 1e-6);
    assert_eq!(again.came[1], None);
}

#[test]
fn it_begins_at_the_trades_of_its_own_minute_and_by_the_rule_where_they_are_no_answer() {
    let fell = |put: Option<f64>| Handed::fell(1).with(LATER, PUT, put);
    let quiet = answer(&Handed::fell(1), LATER, &case(Asked::Put, 420.0));
    let usual = quiet.traded.unwrap();
    for asked in [Asked::Put, Asked::Straddle] {
        for dearer in [-1.5, 6.0] {
            let day = fell(Some(usual + dearer));
            let traded = answer(&day, LATER, &case(asked, 420.0)).traded.unwrap();
            let told = answer(&day, LATER, &case(asked, traded));
            assert!((told.worth_now.unwrap() - traded).abs() < 0.006);
            if asked == Asked::Put {
                let level = told.levels[0][0].unwrap().unwrap();
                assert!((level - told.index).abs() < 0.02, "{level}");
            }
        }
    }
    for put in [None, Some(20_000.0)] {
        let day = fell(put);
        let told = answer(&day, LATER, &case(Asked::Put, 420.0));
        let ruled = here(&day, LATER, |now, _| now.worth_now(&[PUT]).unwrap());
        assert_eq!((told.traded, told.worth_now), (put, Ok(ruled)));
    }
}

#[test]
fn after_three_on_an_expiry_day_nothing_later_is_told() {
    let mut asked = case(Asked::Put, 420.0);
    asked.came = [Some(24_500.0); 3];
    let told = answer(&Handed::fell(0), 300, &asked);
    let is_late = |found: Option<Result<f64, Untold>>| found == Some(Err(Untold::TooLate));
    assert_eq!(
        told.levels.map(|[below, _]| is_late(below)),
        [false, false, true, true]
    );
    assert_eq!(told.came.map(is_late), [false, true, true]);
}

#[test]
fn every_case_has_its_line_and_what_was_not_told_its_reason() {
    let asked = case(Asked::Put, 5_000.0);
    let told = answer(&Handed::fell(0), 300, &asked);
    let shut = (asked.clone(), Err("2024-02-04 is shut, kept".to_string()));
    let csv = answers_csv(&[shut, (asked, Ok(told))]);
    let lines: Vec<Vec<&str>> = csv.lines().map(|line| line.split(',').collect()).collect();
    let [head, first, second] = lines.try_into().unwrap();
    assert_eq!(
        head[..6],
        [
            "case",
            "refused",
            "days_left",
            "index",
            "traded",
            "worth_now"
        ]
    );
    assert_eq!(
        head[6..9],
        ["at_once_below", "at_once_above", "in_30_below"]
    );
    assert_eq!(head[14..], ["rule_30", "rule_60", "rule_120"]);
    assert_eq!((head.len(), first.len(), second.len()), (17, 17, 17));
    assert_eq!(first[..3], ["1", "2024-02-04 is shut; kept", ""]);
    assert_eq!(second[..4], ["2", "", "0", "24600.00"]);
    assert_eq!(second[6..10], ["out_of_reach", "", "out_of_reach", ""]);
    assert_eq!(second[10], "too_late");
}
