use super::*;
use crate::whatif::judge::Missed;
use crate::whatif::later::tests::{FORM, rule_of, week};
use crate::whatif::later::{Numbers, bending, later_day};
use crate::whatif::made::weekdays;
use crate::whatif::make::Ruled;
use crate::whatif::measure::made_from;
use crate::whatif::measure::tests::setting;
use crate::whatif::report::measured_json;
use crate::whatif::threads::spread;
use std::collections::BTreeSet;
use time::Date;
use time::macros::date;

#[test]
fn a_market_s_later_days_are_told_by_group_and_agree_with_the_rule_s_own_report() {
    let (whole, measured) = week();
    let setting = setting(4);
    let rule = rule_of(&measured.kept.years);
    let its_own: Its = Later::ALL
        .map(|group| {
            let days = whole.days.iter();
            let days = days.filter(|day| Later::of(day.day().days_left) == Some(group));
            let days: Vec<_> = days.collect();
            (group, made_from(&days, &setting, |day| whole.read(day)))
        })
        .into();
    let read = spread(4, &whole.days, |day| {
        let judged = whole.read(day).ok()?;
        let year = judged.day.date.year();
        let later = Later::of(judged.day.days_left).and_then(|group| {
            let shared = rule.for_year(year)?;
            let rule = its_own[&group].iter().find(|rule| rule.year == year);
            let its_own = rule.map(|rule| Ruled { form: FORM, rule });
            let numbers = Numbers { shared, its_own };
            Some(later_day(&judged, setting.numbers.start_every, numbers))
        });
        Some((later, bending(&judged, 3_600)))
    });
    let (later, bending): (Vec<_>, Vec<_>) = read.into_iter().flatten().unzip();
    let days: Vec<LaterDay> = later.into_iter().flatten().collect();
    let found = Found {
        form: FORM,
        its_own: &its_own,
        days: &days,
        bending: &bending,
        trading: &whole.held.trading,
    };
    let told = later_json(&found, &setting.limits, 50);
    let named: BTreeSet<&String> = told["groups"].as_object().unwrap().keys().collect();
    let names = ["2", "2_or_more", "3", "4_or_more"].map(String::from);
    assert_eq!(named, names.iter().collect());
    let of = |name: &str| told["groups"][name]["days"].as_u64().unwrap();
    assert_eq!(of("2") + of("3") + of("4_or_more"), of(TOGETHER));
    assert!(of("2") >= 10);

    let report = measured_json(measured, &[]);
    let own = report["errors"].as_array().unwrap().iter();
    let own = own.filter(|row| row["by"] == "group" && row["of"] == TOGETHER);
    let own: Vec<&Value> = own.collect();
    let control = told["errors_as_the_rule_s_own_report_has_them"].as_array();
    let control = control.unwrap();
    assert_eq!(
        (control.len(), own.len()),
        (After::ALL.len(), After::ALL.len())
    );
    for (told, own) in control.iter().zip(own) {
        for same in ["after", "days", "options", "m", "k"] {
            assert_eq!(told[same], own[same], "{same}");
        }
        assert_eq!(told["shared"], own[FORM.name()]);
    }

    for row in told["groups"]["3"]["its_own_numbers"].as_array().unwrap() {
        assert_eq!(
            (&row["form"], &row["group"]),
            (&json!("b_one"), &json!(TOGETHER))
        );
    }
    let lacks = |name: &str| {
        let rows = told["groups"][name]["shared_for_want_of_days"].as_array();
        let rows = rows.unwrap().iter();
        rows.map(|row| row["year"].as_i64().unwrap())
            .collect::<BTreeSet<i64>>()
    };
    assert_eq!(
        told["groups"][TOGETHER]["shared_for_want_of_days"],
        json!(null)
    );
    assert_eq!((lacks("2"), lacks("3")), ([2020].into(), [2020].into()));
    let bends = told["the_bend"]["each"].as_array().unwrap();
    let left: Vec<&Value> = bends.iter().map(|row| &row["days_left"]).collect();
    assert_eq!(left, ["1", "2", "3", "4_or_more"]);
    for row in bends {
        assert!(row["by_day"]["gains"][5].is_f64(), "{row}");
        let nights = &row["over_the_night"];
        assert!(nights["days"].as_u64().unwrap() >= 10);
        assert!(nights["log_of_the_time_gone"].as_f64().unwrap() > 0.0);
        assert!(nights["one_move_away"]["evening"].as_f64().unwrap() > 0.0);
    }
    assert_eq!(told["judges"], false);
}

fn at(way: Way, is_a_put: bool, distance: Distance) -> Place {
    Place {
        after: After::Sixty,
        way,
        is_a_put,
        distance,
        hour: Hour::Noon,
    }
}

fn made_up(date: Date, days_left: usize, off: [f64; TOLD]) -> LaterDay {
    let mut cells = BTreeMap::new();
    for way in Way::ALL {
        for is_a_put in [true, false] {
            for distance in Distance::JUDGED {
                let its = (way, is_a_put, distance) == (Way::Rise, false, Distance::Near);
                let off = if its { off } else { [1.0, 1.0, -0.1, 0.05] };
                let sums = Sums {
                    options: 2,
                    time_value: 40.0,
                    signed: off.map(|off| 2.0 * off),
                    missed: off.map(|off| 2.0 * off.abs()),
                };
                cells.insert(at(way, is_a_put, distance), sums);
            }
        }
    }
    LaterDay {
        errors: DayErrors {
            date,
            days_left,
            vix: 12.0,
            largest: [0.0; 2],
            gaps: [None; 2],
            rows: Vec::new(),
            fast: Vec::new(),
            missed: Missed::new(),
        },
        cells,
    }
}

fn made_up_days(count: usize) -> Vec<LaterDay> {
    let dates = weekdays(date!(2021 - 01 - 04), count).into_iter();
    let days = dates.enumerate().map(|(at, date)| {
        let turn = if at % 2 == 0 { 1.0 } else { -1.0 };
        made_up(date, 2, [2.0, 2.0, -1.0 + turn / 2.0, turn])
    });
    days.collect()
}

#[test]
fn a_cell_missed_day_after_day_on_one_side_is_named_and_one_that_scatters_is_not() {
    let days = made_up_days(60);
    let told = one_way(&days.iter().collect::<Vec<_>>(), 100);
    let cells = told["cells"].as_array().unwrap();
    assert_eq!(cells.len(), 36);
    let names: BTreeSet<&str> = cells
        .iter()
        .map(|row| row["cell"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 36);
    let name = "calls below_half_a_percent after a rise at 60";
    let row = cells.iter().find(|row| row["cell"] == name).unwrap();
    let of = |rule: &str| row[rule]["missed_of_the_time_value"].as_f64().unwrap();
    assert!((of("shared") + 1.0 / 20.0).abs() < 1e-9 && of("its_own").abs() < 1e-9);
    assert!((row["shared"]["rupees"].as_f64().unwrap() + 1.0).abs() < 1e-9);
    assert_eq!(row["days"], 60);
    assert_eq!(row["shared"]["outside_luck"], true);
    assert_eq!(row["its_own"]["outside_luck"], false);
    let outside = told["outside_luck"]["shared"].as_array().unwrap();
    assert_eq!(
        outside.len(),
        12 + 4,
        "a steady miss is outside however small"
    );
    let close = cells.iter().filter(|row| row["days"] == 0).count();
    assert_eq!(close, 12 + 8);

    let few = made_up_days(39);
    let told = one_way(&few.iter().collect::<Vec<_>>(), 100);
    assert_eq!(told["outside_luck"]["shared"], json!([]));
}

#[test]
fn a_group_s_own_numbers_are_told_beside_the_shared_with_how_often_they_miss_less() {
    let days = made_up_days(40);
    let rows = missed(&days.iter().collect::<Vec<_>>(), 200);
    let of = |side: &str, distance: &str| {
        let mut rows = rows.iter();
        let row = rows.find(|row| row["side"] == side && row["distance"] == distance);
        row.unwrap().clone()
    };
    assert_eq!(rows.len(), 9);
    let far = of("fall", "1_to_3_percent");
    assert_eq!(
        (&far["days"], &far["time_value"]),
        (&json!(40), &json!(20.0))
    );
    assert!((far["missed"]["shared"].as_f64().unwrap() - 0.1).abs() < 1e-9);
    let share = &far["missed_of_the_time_value"]["m"];
    assert!((share.as_f64().unwrap() - 0.05).abs() < 1e-9);
    let near = of("rise", "below_1_percent");
    let less = near["misses_less"]["its_own_than_the_shared"]["by"]
        .as_f64()
        .unwrap();
    let (shared, own) = ((3.0 * 0.1 + 1.0) / 4.0, (3.0 * 0.05 + 1.0) / 4.0);
    assert!((less - (1.0 - own / shared)).abs() < 1e-9, "{less}");
}
