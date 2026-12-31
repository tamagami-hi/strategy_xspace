use super::{AHEAD, Asked, Down, Goes, Here, MINUTE, Row, TIMES, Untold, Volatility, Way, When};
use crate::whatif::behind::named_tests::a_clock_that_changes;
use crate::whatif::between::tests::ByMinutes;
use crate::whatif::handed::{CALL, Handed, LATER, PUT};
use crate::whatif::here::tests::{here, here_by};
use crate::whatif::price::Contract;
use time::macros::date;

const LATER_ONES: [u64; 4] = super::LATER;
const LEVELS: [f64; 5] = [24_600.0, 24_700.0, 24_800.0, 24_900.0, 25_000.0];

fn asked(legs: &[Contract], down: Down) -> Asked {
    Asked {
        legs: legs.to_vec(),
        levels: LEVELS.to_vec(),
        wanted: 420.0,
        down,
    }
}

fn worth(row: &Row) -> Vec<f64> {
    row.cells.iter().map(|cell| cell.unwrap().worth).collect()
}

const BY_TIME: Down = Down::Time { goes: None };

#[test]
fn the_rows_go_two_hours_on_stop_before_three_on_an_expiry_day_and_end_with_the_settlement() {
    let minutes = |days_left: usize, minute: usize| {
        here(&Handed::fell(days_left), minute, |here, known| {
            let rows = here.grid(&asked(&[PUT], BY_TIME)).unwrap();
            let (last, others) = rows.split_last().unwrap();
            assert!(last.is_settlement && last.second == here.steps.behind.settles());
            assert_eq!(last.yearly, None);
            let since = others
                .iter()
                .map(|row| (row.second - known.second()) / MINUTE);
            assert!(
                others
                    .iter()
                    .all(|row| !row.is_settlement && row.yearly.is_some())
            );
            since.collect::<Vec<u64>>()
        })
    };
    assert_eq!(minutes(0, LATER), AHEAD);
    assert_eq!(minutes(0, 285), [0, 15, 30]);
    assert_eq!(minutes(0, 350), [0]);
    assert_eq!(minutes(1, 285), [0, 15, 30, 60]);
    assert_eq!(minutes(1, 350), [0, 15]);
}

#[test]
fn every_cell_stands_in_the_column_of_its_level_and_time_eats_near_the_strike() {
    here(&Handed::fell(0), LATER, |here, _| {
        let [put, call, both] = [&[PUT][..], &[CALL], &[CALL, PUT]].map(|legs| {
            let rows = here.grid(&asked(legs, BY_TIME)).unwrap();
            rows.iter().map(worth).collect::<Vec<Vec<f64>>>()
        });
        for (at, row) in put.iter().enumerate() {
            assert!(row.windows(2).all(|two| two[0] > two[1]));
            assert!(call[at].windows(2).all(|two| two[0] <= two[1]));
            for column in 0..LEVELS.len() {
                assert_eq!(both[at][column], call[at][column] + put[at][column]);
            }
        }
        let near = LEVELS.len() - 1;
        assert!(
            both.windows(2).all(|two| two[0][near] > two[1][near]),
            "{both:?}"
        );
        assert_eq!(both.last().unwrap()[near], 0.0);
    });
}

#[test]
fn the_row_of_now_asks_the_rule_for_a_quarter_of_an_hour_whatever_price_is_looked_for() {
    here_by(&ByMinutes, (&Handed::fell(1), LATER), |here, _| {
        let when = When::At {
            second: here.second(),
            minutes: 15.0,
        };
        let there = here.worth(&[PUT], (LEVELS[0], when), Volatility::AS_IT_GOES);
        for wanted in [420.0, 300.0] {
            let mut asked = asked(&[PUT], BY_TIME);
            asked.wanted = wanted;
            let rows = here.grid(&asked).unwrap();
            assert_eq!(rows[0].cells[0].unwrap().worth, there.unwrap());
            let level = here.needs(&[PUT], wanted, (when, Volatility::AS_IT_GOES), Way::Fall);
            assert_eq!(rows[0].needs, [Some(level), None]);
        }
    });
}

#[test]
fn a_level_beyond_the_rule_s_reach_has_no_cell_and_the_others_keep_theirs() {
    here(&Handed::fell(1), LATER, |here, _| {
        let mut asked = asked(&[PUT], BY_TIME);
        asked.levels = vec![24_000.0, 24_800.0];
        for row in here.grid(&asked).unwrap() {
            let far = if row.is_settlement {
                None
            } else {
                Some(Untold::OutOfReach)
            };
            assert_eq!(row.cells[0].err(), far);
            assert!(row.cells[1].is_ok());
        }
    });
}

#[test]
fn a_volatility_of_ones_own_is_reached_along_the_market_s_clock_and_then_stays() {
    let mut lively_until_the_125th = Handed::fell(0);
    lively_until_the_125th.world.past = a_clock_that_changes(date!(2021 - 12 - 01));
    here(&lively_until_the_125th, 100, |here, _| {
        let goes = Goes {
            yearly: 0.30,
            within: 60,
        };
        let rows = here
            .grid(&asked(&[PUT], Down::Time { goes: Some(goes) }))
            .unwrap();
        let own: Vec<f64> = rows.iter().filter_map(|row| row.yearly).collect();
        let now = here.yearly_now(PUT.strike).unwrap();
        assert!((own[0] - now).abs() < 1e-9 && now < 0.30);
        assert!(own[0] < own[1] && own[1] < own[2] && own[2] < own[3]);
        for later in &own[3..] {
            assert!((later - 0.30).abs() < 1e-9);
        }
        let left = |ahead: u64| {
            here.moment(here.index(), here.second() + ahead * MINUTE)
                .tau
        };
        let share = (left(0) - left(15)) / (left(0) - left(60));
        assert!(share > 0.3, "by the watch it would be a quarter: {share}");
        assert!((own[1] - (now + share * (0.30 - now))).abs() < 1e-9);
    });
}

#[test]
fn down_the_side_of_volatility_stand_its_times_at_one_minute() {
    here(&Handed::fell(0), LATER, |here, _| {
        for later in LATER_ONES {
            let rows = here
                .grid(&asked(&[CALL, PUT], Down::Volatility { later }))
                .unwrap();
            let times: Vec<f64> = rows.iter().filter_map(|row| row.times).collect();
            assert_eq!(times, TIMES);
            let second = here.second() + later * MINUTE;
            assert!(
                rows.iter()
                    .all(|row| row.second == second && !row.is_settlement)
            );
            let as_now = here.grid(&asked(&[CALL, PUT], BY_TIME)).unwrap();
            let as_now = as_now.iter().find(|row| row.second == second).unwrap();
            assert_eq!(worth(&rows[2]), worth(as_now));
            assert!(
                rows.windows(2)
                    .all(|two| worth(&two[0])[4] < worth(&two[1])[4])
            );
        }
    });
    here(&Handed::fell(0), 300, |here, _| {
        let asked = asked(&[PUT], Down::Volatility { later: 60 });
        assert_eq!(here.grid(&asked), Err(Untold::TooLate));
    });
}

#[test]
fn nothing_after_the_minute_is_read() {
    Handed::fell(1).played(LATER, |day, known, behind| {
        let steps = crate::whatif::steps::Steps {
            known,
            behind,
            dialled: &crate::whatif::behind::tests::RULE,
        };
        Here::now(steps)
            .grid(&asked(&[CALL, PUT], BY_TIME))
            .unwrap();
        assert_eq!(day.latest.get(), known.second());
    });
}
