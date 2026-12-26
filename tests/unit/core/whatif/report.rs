use super::*;
use crate::whatif::form::Way;
use crate::whatif::made::Market;
use crate::whatif::make::tests::{BESIDE, beside, years};
use crate::whatif::measure::tests::{TRUE, setting, true_market, whole_of};
use crate::whatif::nights::nights_csv;
use crate::whatif::own::own_csv;
use time::macros::date;

fn events() -> Vec<(Date, String)> {
    let first = true_market().kept.errors[0].date;
    vec![(first, "budget".to_string())]
}

fn names() -> Vec<&'static str> {
    Form::all().map(Form::name).collect()
}

#[test]
fn the_report_is_the_same_to_the_byte_on_one_thread_and_on_three() {
    let dates = years().into_iter().enumerate();
    let dates = dates.filter(|(at, _)| at % 24 < 8).map(|(_, date)| date);
    let whole = whole_of(Market {
        strikes_a_side: 10,
        ..Market::of(TRUE, dates.collect())
    });
    let by = |threads| {
        let mut setting = setting(threads);
        setting.numbers.least_days = 2;
        let measured = whole.measured(&setting);
        (
            serde_json::to_string(&measured_json(&measured, &events())).unwrap(),
            days_csv(&measured.kept.errors, &names()) + &gaps_csv(&measured.kept.errors),
            own_csv(&measured.own),
            nights_csv(&measured.nights),
        )
    };
    let one = by(1);
    assert!(one.0.len() > 10_000 && one.1.len() > 10_000);
    assert!(one.2.lines().count() > 5_000 && one.3.lines().count() > 10);
    assert_eq!(by(3), one);
}

#[test]
fn the_report_holds_every_dial_every_error_and_every_mark() {
    let measured = true_market();
    let report = measured_json(measured, &events());
    let about = report["about_time_and_drift"].as_str().unwrap();
    assert!(about.contains("only together"));
    assert_eq!(report["days"]["judged"], 72);
    assert_eq!(report["days"]["tested"], 48);
    let dials = report["dials"].as_array().unwrap();
    let made: usize = measured
        .kept
        .years
        .iter()
        .map(|rule| {
            let all = Form::all().flat_map(|form| {
                crate::whatif::form::Key::all().filter_map(move |key| rule.at(form, key))
            });
            all.count()
        })
        .sum();
    assert_eq!(dials.len(), made);
    for name in [
        "year", "form", "after", "group", "way", "dial", "ranges", "days", "from",
    ] {
        assert!(dials[0].get(name).is_some(), "{name}");
    }
    assert!(
        dials
            .iter()
            .all(|dial| !dial["ranges"].as_array().unwrap().is_empty())
    );
    assert!(!report["own"].as_array().unwrap().is_empty());
    let nights = report["nights"].as_array().unwrap();
    let counted: u64 = nights.iter().filter_map(|row| row["nights"].as_u64()).sum();
    assert_eq!(counted, 36);
    let marks = report["marks"]["each"].as_array().unwrap();
    assert_eq!(
        (marks.len(), &report["marks"]["all_passed"]),
        (3, &json!(true))
    );
    assert!(marks.iter().all(|mark| mark["passed"] == true));
    let errors = report["errors"].as_array().unwrap();
    let by: std::collections::BTreeSet<&str> =
        errors.iter().filter_map(|row| row["by"].as_str()).collect();
    assert_eq!(
        by.into_iter().collect::<Vec<&str>>(),
        [
            "all", "distance", "event", "fast", "group", "hour", "option", "side", "year"
        ]
    );
    let falls = errors
        .iter()
        .find(|row| row["by"] == "fast" && row["of"] == "fall" && row["after"] == "60")
        .unwrap();
    let held = measured.kept.errors.iter().flat_map(|day| &day.fast);
    let held = held.filter(|fast| fast.way == Way::Fall && fast.after == After::Sixty);
    let means: Vec<f64> = held
        .map(|fast| fast.errors[0] / f64::from(fast.options))
        .collect();
    assert_eq!(falls["days"], means.len());
    let mean = means.iter().sum::<f64>() / means.len() as f64;
    assert!((falls["m"].as_f64().unwrap() - mean).abs() < 1e-9);
    let budget = errors.iter().find(|row| row["of"] == "budget").unwrap();
    assert_eq!(budget["days"], 1);
    assert!(budget["m"].as_f64().is_some() && budget["b_one"].as_f64().is_some());
}

#[test]
fn what_was_left_out_is_named_with_every_date() {
    let of = |date, reason: &str| (date, reason.to_string());
    let left_out = vec![
        of(date!(2021 - 03 - 02), "no_vix"),
        of(date!(2020 - 12 - 30), "day_not_held"),
        of(date!(2020 - 12 - 24), "no_vix"),
    ];
    assert_eq!(
        json!(reasons(&left_out)),
        json!([
            {"reason": "day_not_held", "days": 1, "first": "2020-12-30", "last": "2020-12-30",
             "dates": ["2020-12-30"]},
            {"reason": "no_vix", "days": 2, "first": "2020-12-24", "last": "2021-03-02",
             "dates": ["2020-12-24", "2021-03-02"]}])
    );
}

#[test]
fn what_is_missed_on_days_that_only_make_dials_is_counted_apart() {
    let measured = true_market();
    let report = measured_json(measured, &[]);
    let untraded = "contract_not_traded_at_the_end";
    let of = |days: &[&Missed]| days.iter().map(|missed| missed[untraded]).sum::<u64>();
    let making: Vec<&Missed> = measured.looked[..24]
        .iter()
        .map(|day| &day.missed)
        .collect();
    let tested: Vec<&Missed> = measured.kept.errors.iter().map(|day| &day.missed).collect();
    assert!(of(&making) > 0);
    let made = &report["missed_on_days_that_only_make_dials"];
    assert_eq!(made[untraded], of(&making));
    assert_eq!(report["missed"][untraded], of(&tested));
}

#[test]
fn the_fast_days_are_counted_by_year_with_0_or_1_day_left() {
    let report = measured_json(true_market(), &[]);
    let fast = report["fast_days"].as_array().unwrap();
    let years: Vec<i64> = fast.iter().filter_map(|row| row["year"].as_i64()).collect();
    assert_eq!(years, [2019, 2020, 2021]);
    for row in fast {
        assert_eq!(
            (row["falls"].as_u64(), row["rises"].as_u64()),
            (Some(12), Some(12))
        );
        assert_eq!(row["falls_of_1_percent"], 12);
    }
}

#[test]
fn a_day_s_gaps_are_one_line_and_an_unknown_one_stays_empty() {
    let mut day = true_market().kept.errors[0].clone();
    day.gaps = [Some(-1.25), None];
    let line = format!("{},{},-1.2500,", day.date, day.days_left);
    let text = gaps_csv(&[day]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "date,days_left,forward_less_index_at_09_20,forward_less_index_at_the_close",
            &line
        ]
    );
}

#[test]
fn a_day_s_line_holds_its_side_its_time_and_the_error_of_every_rule() {
    let measured = true_market();
    let text = days_csv(&measured.kept.errors, &names());
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some(
            "date,days_left,side,after,start,options,m,k,a_one,a_calm_nervous,a_grows,\
             b_one,b_calm_nervous,b_grows,\
             c_one,c_calm_nervous,c_grows"
        )
    );
    let first = &measured.kept.errors[0];
    let way = match first.is_fast(Way::Fall) {
        true => Way::Fall,
        false => Way::Rise,
    };
    let held: Vec<Vec<&str>> = lines
        .map(|line| line.split(',').collect())
        .take_while(|cells: &Vec<&str>| cells[0] == first.date.to_string())
        .collect();
    assert!(held.iter().all(|cells| cells.len() == 17));
    let of = |side: String, after: &str| {
        let found = held
            .iter()
            .find(|cells| cells[2] == side && cells[3] == after);
        found.unwrap_or_else(|| panic!("{side} {after}"))
    };
    let written = |cells: &[&str]| -> Vec<f64> {
        cells[6..]
            .iter()
            .map(|cell| cell.parse().unwrap())
            .collect()
    };
    let near = |written: Vec<f64>, means: Vec<f64>| {
        assert_eq!(written.len(), means.len());
        let pairs = written.iter().zip(&means);
        assert!(
            pairs.clone().all(|(a, b)| (a - b).abs() < 1e-6),
            "{pairs:?}"
        );
    };
    let whole = of(way.name().to_string(), "60");
    assert_eq!((whole[1], whole[4]), (&*first.days_left.to_string(), ""));
    let hour = |row: &Row| row.key.after == After::Sixty && row.is_judged();
    near(written(whole), first.means(hour).unwrap());
    let start = of(format!("fast_{}", way.name()), "close");
    let fast = first.fast.iter().find(|fast| fast.after == After::Close);
    let fast = fast.unwrap();
    assert_eq!(start[4], "11:24");
    assert_eq!(start[5], fast.options.to_string());
    let options = f64::from(fast.options);
    near(
        written(start),
        fast.errors.iter().map(|error| error / options).collect(),
    );
}

#[test]
fn what_the_steps_of_volatility_s_own_part_went_without_is_counted_over_all_days() {
    let mut measured = true_market().clone();
    for day in &mut measured.own {
        day.missed.clear();
    }
    for day in &mut measured.own[..2] {
        day.missed.insert("start_no_frame".to_string(), 2);
    }
    let report = measured_json(&measured, &[]);
    assert_eq!(report["own_missed"], json!({"start_no_frame": 4}));
}

#[test]
fn every_dial_is_listed_with_what_time_alone_does() {
    let rows = dials(&[beside(BESIDE)]);
    assert_eq!(rows[0]["after"], "close");
    assert_eq!(
        (&rows[0]["time"], &rows[0]["drift"]),
        (&json!(0.4), &json!(0.3))
    );
    for name in ["time_range", "drift_range"] {
        assert_eq!(rows[0].get(name), Some(&Value::Null), "{name}");
    }
    assert_eq!(rows[0]["drift_points_an_hour"], 0.0);
    assert_eq!(rows[0]["drift_inside"], true);
    assert_eq!(rows[0]["time_inside"], true);
    for finding in ["time_alone_as", "drift_told_from_0"] {
        assert_eq!(rows[0].get(finding), None, "{finding}");
    }
}

#[test]
fn ordinary_falls_and_rises_have_rows_of_their_own() {
    let measured = true_market();
    let report = measured_json(measured, &[]);
    let errors = report["errors"].as_array().unwrap();
    let mut means = Vec::new();
    for way in Way::ALL {
        let row = errors
            .iter()
            .find(|row| row["by"] == "side" && row["of"] == way.name() && row["after"] == "60")
            .unwrap();
        let of_side = |row: &Row| {
            let asked = row.key.after == After::Sixty && row.key.way == way;
            asked && row.key.group.is_marked() && row.is_judged()
        };
        let days = measured.kept.errors.iter();
        let held: Vec<Vec<f64>> = days.filter_map(|day| day.means(of_side)).collect();
        assert_eq!(row["days"], held.len());
        let mean = held.iter().map(|errors| errors[0]).sum::<f64>() / held.len() as f64;
        assert!((row["m"].as_f64().unwrap() - mean).abs() < 1e-9);
        means.push(mean);
    }
    assert!((means[0] - means[1]).abs() > 0.01, "{means:?}");
}

#[test]
fn a_drift_at_an_end_of_its_search_is_marked_and_listed_once_a_year_time_and_group() {
    let measured = true_market();
    assert_eq!(
        measured.kept.numbers.drifts, 0,
        "0 is both ends of this search"
    );
    let report = measured_json(measured, &[]);
    let dials = report["dials"].as_array().unwrap();
    for dial in dials {
        assert_eq!(
            (&dial["inside"], &dial["drift_inside"]),
            (&json!(false), &json!(false))
        );
    }
    let edge = report["drifts_at_the_edge"].as_array().unwrap();
    let place = |row: &Value| ["year", "after", "group"].map(|name| row[name].to_string());
    let listed: BTreeSet<_> = edge.iter().map(place).collect();
    assert_eq!(listed.len(), edge.len());
    let used = dials
        .iter()
        .map(|dial| ["year", "after", "from"].map(|name| dial[name].to_string()));
    assert_eq!(listed, used.collect::<BTreeSet<_>>());
    assert!(edge.iter().all(|row| row["drift"] == 0.0));
    let about = report["about_drifts_at_the_edge"].as_str().unwrap();
    assert!(about.contains("not widened"), "{about}");
}

#[test]
fn a_time_dial_at_an_end_of_its_search_is_marked_and_listed_and_changes_nothing_else() {
    let measured = true_market();
    let report = measured_json(measured, &[]);
    let dials = report["dials"].as_array().unwrap();
    let ends = [json!(0.0), json!(1.0)];
    for dial in dials {
        let at_an_end = ends.contains(&dial["time"]);
        assert_eq!(dial["time_inside"], !at_an_end);
    }
    let place = |row: &Value, group| ["year", "after", group].map(|name| row[name].to_string());
    let marked = dials.iter().filter(|dial| dial["time_inside"] == false);
    let marked: BTreeSet<_> = marked.map(|dial| place(dial, "from")).collect();
    let edge = report["times_at_the_edge"].as_array().unwrap();
    let listed: BTreeSet<_> = edge.iter().map(|row| place(row, "group")).collect();
    assert_eq!((listed.len(), &listed), (edge.len(), &marked));
    assert!(edge.iter().all(|row| ends.contains(&row["time"])));
    assert!(edge.iter().all(|row| row.get("drift").is_none()));
    let about = report["about_times_at_the_edge"].as_str().unwrap();
    assert!(about.contains("judges nothing"), "{about}");
}
