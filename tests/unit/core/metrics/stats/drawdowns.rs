use super::super::fixture::{assert_near, assert_reference, days, expected, iso, net};
use super::*;

fn walk(values: &[(&str, i64)]) -> Vec<DayPnl> {
    values
        .iter()
        .map(|(date, net)| DayPnl {
            date: iso(date),
            net: *net,
        })
        .collect()
}

#[test]
fn a_recovered_episode_worked_by_hand() {
    let days = walk(&[
        ("2026-07-27", 100),
        ("2026-07-28", -40),
        ("2026-07-29", -30),
        ("2026-07-31", 80),
    ]);
    assert_eq!(
        episodes(&days),
        vec![DrawdownEpisode {
            start: Some(iso("2026-07-27")),
            trough: iso("2026-07-29"),
            recovery: Some(iso("2026-07-31")),
            depth: 70,
            trading_days: 3,
            calendar_days: 4,
        }]
    );
}

#[test]
fn a_first_day_loss_starts_with_the_run_and_a_last_one_is_censored() {
    let days = walk(&[("2026-07-27", -50), ("2026-07-28", 10), ("2026-07-31", -5)]);
    assert_eq!(
        episodes(&days),
        vec![DrawdownEpisode {
            start: None,
            trough: iso("2026-07-27"),
            recovery: None,
            depth: 50,
            trading_days: 3,
            calendar_days: 5,
        }]
    );
}

#[test]
fn the_trough_is_the_first_of_two_equal_lows() {
    let days = walk(&[
        ("2026-07-27", 100),
        ("2026-07-28", -50),
        ("2026-07-29", 20),
        ("2026-07-30", -20),
    ]);
    assert_eq!(episodes(&days)[0].trough, iso("2026-07-28"));
}

#[test]
fn touching_the_peak_ends_an_episode_and_the_next_starts_there() {
    let days = walk(&[
        ("2026-07-27", 100),
        ("2026-07-28", -50),
        ("2026-07-29", 50),
        ("2026-07-30", -10),
    ]);
    let found = episodes(&days);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].recovery, Some(iso("2026-07-29")));
    assert_eq!(found[1].start, Some(iso("2026-07-29")));
}

#[test]
fn no_loss_no_episode() {
    let days = walk(&[("2026-07-27", 100), ("2026-07-28", 0), ("2026-07-29", 50)]);
    assert_eq!(episodes(&days), Vec::new());
    assert_eq!(episodes(&[]), Vec::new());
}

#[test]
fn the_deepest_come_first_and_a_tie_keeps_the_earlier() {
    let days = walk(&[
        ("2026-07-27", 100),
        ("2026-07-28", -30),
        ("2026-07-29", 30),
        ("2026-07-30", -70),
        ("2026-07-31", 70),
        ("2026-08-03", -30),
        ("2026-08-04", 30),
    ]);
    let found = deepest(&episodes(&days), 2);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].depth, 70);
    assert_eq!(found[1].depth, 30);
    assert_eq!(found[1].trough, iso("2026-07-28"));
}

#[test]
fn every_episode_matches_the_walked_fixture() {
    let all = expected();
    let wanted = all["days"]["episodes"].as_array().expect("episodes");
    let found = episodes(&days());
    assert_eq!(found.len(), wanted.len());
    for (episode, want) in found.iter().zip(wanted) {
        let date = |key: &str| want[key].as_str().map(iso);
        assert_eq!(episode.start, date("start"));
        assert_eq!(Some(episode.trough), date("trough"));
        assert_eq!(episode.recovery, date("recovery"));
        assert_eq!(
            episode.depth,
            i128::from(want["depth"].as_i64().expect("a depth"))
        );
        assert_eq!(
            episode.trading_days as i64,
            want["trading_days"].as_i64().expect("trading days")
        );
        assert_eq!(
            episode.calendar_days,
            want["calendar_days"].as_i64().expect("calendar days")
        );
    }
}

#[test]
fn max_drawdown_and_time_under_water_worked_by_hand() {
    let pnl = [-100, 100, 50, -10, 10];
    assert_eq!(max_drawdown(&pnl), Some(100));
    assert_near(time_under_water(&pnl), 0.4, 1e-15);
    assert_eq!(max_drawdown(&[10, 20]), Some(0));
    assert_near(time_under_water(&[10, 20]), 0.0, 0.0);
}

#[test]
fn an_empty_series_has_neither() {
    assert_eq!(max_drawdown(&[]), None);
    assert_eq!(time_under_water(&[]), None);
}

#[test]
fn drawdowns_match_skfolio() {
    let net = net();
    let found = max_drawdown(&net).map(|depth| depth as f64);
    assert_reference("ratios", "max_drawdown", found);
    assert_reference("ratios", "time_under_water", time_under_water(&net));
}
