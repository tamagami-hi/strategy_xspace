use super::*;
use crate::archive::chain::columns::{Column, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::parse_date;
use crate::archive::support::{named, write_day_file};
use crate::registry::key::{Index, Key};
use crate::registry::record::{KeyRecord, Record};
use crate::registry::table::Registry;
use crate::spec::document::Direction;
use crate::spec::values::{ParamOr, Ratio};
use crate::view::View;
use std::sync::Arc;
use time::macros::date;

const FIRST_MS: u64 = 1_793_164_500_000;
const SPOT: i64 = 2_400_050;

#[derive(Clone, Copy)]
struct Quoted {
    ltp: i64,
    oi: i64,
    volume: i64,
    bid: i64,
    ask: i64,
}

const TRADED: Quoted = Quoted {
    ltp: 0,
    oi: 1_000,
    volume: 50,
    bid: 0,
    ask: 0,
};

fn traded(ltp: i64) -> Quoted {
    Quoted { ltp, ..TRADED }
}

fn untraded(ltp: i64) -> Quoted {
    Quoted {
        volume: 0,
        ..traded(ltp)
    }
}

fn quoted(bid: i64, ask: i64, volume: i64) -> Quoted {
    Quoted {
        ltp: 0,
        oi: 1_000,
        volume,
        bid,
        ask,
    }
}

fn frame(rows: &[(i64, Quoted, Quoted)]) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(FIRST_MS.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(SPOT.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    for side in 0..2 {
        for vector in 0..15 {
            frame.extend((rows.len() as u64).to_le_bytes());
            for (_, call, put) in rows {
                let cell = if side == 0 { call } else { put };
                let value = match vector {
                    0 => cell.ltp,
                    1 => cell.oi,
                    2 => cell.volume,
                    5 => cell.bid,
                    7 => cell.ask,
                    _ => 0,
                };
                frame.extend(value.to_le_bytes());
            }
        }
        if side == 0 {
            frame.extend((rows.len() as u64).to_le_bytes());
            for (strike, _, _) in rows {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    frame
}

struct Chain {
    _root: tempfile::TempDir,
    day: Arc<DayColumns>,
    ids: Registry,
}

fn chain_of(rows: &[(i64, Quoted, Quoted)], unregistered: &[i64], columns: &[Column]) -> Chain {
    let root = tempfile::tempdir().unwrap();
    let bytes = frame(rows);
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &[&bytes]);
    let date = parse_date("2026-10-28").unwrap();
    let day = DayColumns::open(root.path(), named("NIFTY"), date, columns).unwrap();
    let mut ids = Registry::default();
    let mut id = 1;
    for (strike, _, _) in rows.iter().filter(|row| !unregistered.contains(&row.0)) {
        for side in [Side::Call, Side::Put] {
            let key = Key::IndexOption {
                index: Index::classified(named("NIFTY")).unwrap(),
                expiry: date!(2026 - 11 - 03),
                strike_paise: *strike,
                side,
            };
            ids.apply(&Record::Key(KeyRecord { id, key })).unwrap();
            id += 1;
        }
    }
    Chain {
        _root: root,
        day: Arc::new(day),
        ids,
    }
}

fn pick(
    chain: &Chain,
    rule: &StrikeRule,
    side: OptionSide,
    price: SelectionPrice,
) -> Result<i64, Unresolved> {
    picked(chain, rule, side, price, false)
}

fn picked(
    chain: &Chain,
    rule: &StrikeRule,
    side: OptionSide,
    price: SelectionPrice,
    wing: bool,
) -> Result<i64, Unresolved> {
    let mut view = View::new(Arc::clone(&chain.day), &chain.ids);
    view.advance(FIRST_MS / 1000);
    let snapshot = view.latest().unwrap();
    let selecting = Selecting {
        price,
        rates: &[],
        sessions: &[],
        wing,
    };
    strike_position(&snapshot, rule, side, &selecting).map(|position| snapshot.strikes()[position])
}

fn on_ltp(chain: &Chain, rule: &StrikeRule, side: OptionSide) -> Result<i64, Unresolved> {
    pick(chain, rule, side, SelectionPrice::Ltp)
}

fn closest(target: i64) -> StrikeRule {
    StrikeRule::ClosestPremium {
        target_paise: ParamOr::Literal(target),
        max_deviation_paise: None,
    }
}

fn within(target: i64, deviation: i64) -> StrikeRule {
    StrikeRule::ClosestPremium {
        target_paise: ParamOr::Literal(target),
        max_deviation_paise: Some(ParamOr::Literal(deviation)),
    }
}

const NONE: Quoted = Quoted {
    ltp: 0,
    oi: 0,
    volume: 0,
    bid: 0,
    ask: 0,
};

fn gapped_puts(near: Quoted, middle: Quoted) -> Vec<(i64, Quoted, Quoted)> {
    vec![
        (2_380_000, NONE, untraded(600)),
        (2_385_000, NONE, traded(520)),
        (2_390_000, NONE, middle),
        (2_395_000, NONE, near),
        (2_400_000, traded(9_000), traded(8_800)),
        (2_405_000, traded(6_000), NONE),
    ]
}

#[test]
fn a_premium_rule_passes_over_a_strike_whose_ltp_is_yesterday_s_close() {
    let rows = gapped_puts(untraded(500), untraded(700));
    let chain = chain_of(&rows, &[], &WIRE_ORDER);
    assert_eq!(on_ltp(&chain, &closest(500), OptionSide::Pe), Ok(2_385_000));
    let lte = StrikeRule::PremiumLte {
        threshold_paise: ParamOr::Literal(600),
    };
    assert_eq!(on_ltp(&chain, &lte, OptionSide::Pe), Ok(2_385_000));
    let range = StrikeRule::PremiumRange {
        lower_paise: ParamOr::Literal(400),
        upper_paise: ParamOr::Literal(800),
    };
    assert_eq!(on_ltp(&chain, &range, OptionSide::Pe), Ok(2_385_000));
    let gte = StrikeRule::PremiumGte {
        threshold_paise: ParamOr::Literal(510),
    };
    assert_eq!(on_ltp(&chain, &gte, OptionSide::Pe), Ok(2_385_000));
}

#[test]
fn a_premium_rule_takes_the_next_strike_when_the_nearest_has_no_security_id() {
    let rows = gapped_puts(NONE, traded(500));
    let chain = chain_of(&rows, &[2_390_000], &WIRE_ORDER);
    assert_eq!(on_ltp(&chain, &closest(500), OptionSide::Pe), Ok(2_385_000));
}

#[test]
fn a_premium_rule_passes_over_a_strike_with_no_open_interest_since_no_entry_fills_there() {
    let rows = gapped_puts(
        NONE,
        Quoted {
            oi: 0,
            ..traded(500)
        },
    );
    let chain = chain_of(&rows, &[], &WIRE_ORDER);
    assert_eq!(on_ltp(&chain, &closest(500), OptionSide::Pe), Ok(2_385_000));
    let quiet = gapped_puts(NONE, quoted(480, 520, 0));
    let chain = chain_of(&quiet, &[], &WIRE_ORDER);
    assert_eq!(
        pick(&chain, &closest(500), OptionSide::Pe, SelectionPrice::Mid),
        Ok(2_390_000)
    );
    let shut = gapped_puts(
        NONE,
        Quoted {
            oi: 0,
            ..quoted(480, 520, 0)
        },
    );
    let chain = chain_of(&shut, &[], &WIRE_ORDER);
    assert_eq!(
        pick(&chain, &closest(500), OptionSide::Pe, SelectionPrice::Mid),
        Err(Unresolved::NoStrike)
    );
}

#[test]
fn a_strike_whose_volume_and_open_interest_were_not_read_still_counts() {
    let rows = gapped_puts(NONE, traded(500));
    let only_ltp = [Column::Price(PriceField::Ltp)];
    let chain = chain_of(&rows, &[], &only_ltp);
    assert_eq!(on_ltp(&chain, &closest(500), OptionSide::Pe), Ok(2_390_000));
}

#[test]
fn a_straddle_width_needs_both_atm_legs_traded_and_lands_on_a_strike_with_an_id() {
    let width = StrikeRule::StraddleWidth {
        multiplier: ParamOr::Literal(Ratio(1_000_000_000)),
        direction: Direction::Down,
    };
    let rows = vec![
        (2_380_000, NONE, traded(300)),
        (2_385_000, NONE, traded(400)),
        (2_390_000, NONE, traded(500)),
        (2_400_000, traded(9_000), untraded(8_800)),
    ];
    let stale = chain_of(&rows, &[], &WIRE_ORDER);
    assert_eq!(
        on_ltp(&stale, &width, OptionSide::Pe),
        Err(Unresolved::NoPrice)
    );
    let mut rows = rows;
    rows[3].2 = traded(11_000);
    let fresh = chain_of(&rows, &[2_380_000], &WIRE_ORDER);
    assert_eq!(on_ltp(&fresh, &width, OptionSide::Pe), Ok(2_385_000));
    let listed = chain_of(&rows, &[], &WIRE_ORDER);
    assert_eq!(on_ltp(&listed, &width, OptionSide::Pe), Ok(2_380_000));
}

#[test]
fn a_premium_rule_breaks_a_tie_around_atm_toward_out_of_the_money() {
    let rows = vec![
        (2_390_000, traded(300), traded(300)),
        (2_395_000, traded(500), traded(500)),
        (2_400_000, traded(9_000), traded(9_000)),
        (2_405_000, traded(500), traded(500)),
        (2_410_000, traded(300), traded(300)),
    ];
    let chain = chain_of(&rows, &[], &WIRE_ORDER);
    let range = StrikeRule::PremiumRange {
        lower_paise: ParamOr::Literal(400),
        upper_paise: ParamOr::Literal(600),
    };
    let lte = StrikeRule::PremiumLte {
        threshold_paise: ParamOr::Literal(600),
    };
    for rule in [range, lte, closest(500)] {
        assert_eq!(on_ltp(&chain, &rule, OptionSide::Ce), Ok(2_405_000));
        assert_eq!(on_ltp(&chain, &rule, OptionSide::Pe), Ok(2_395_000));
    }
}

#[test]
fn closest_premium_past_its_maximum_deviation_leaves_the_leg_unresolved() {
    let rows = vec![
        (2_390_000, NONE, traded(3_000)),
        (2_395_000, NONE, traded(5_200)),
        (2_400_000, traded(9_000), traded(8_800)),
    ];
    let chain = chain_of(&rows, &[], &WIRE_ORDER);
    assert_eq!(on_ltp(&chain, &closest(500), OptionSide::Pe), Ok(2_390_000));
    assert_eq!(
        on_ltp(&chain, &within(500, 2_499), OptionSide::Pe),
        Err(Unresolved::NoStrike)
    );
    assert_eq!(
        on_ltp(&chain, &within(500, 2_500), OptionSide::Pe),
        Ok(2_390_000)
    );
}

#[test]
fn a_wing_chosen_by_premium_is_strictly_out_of_the_money_never_atm() {
    let rows = vec![
        (2_390_000, traded(900), traded(100)),
        (2_395_000, traded(700), traded(250)),
        (2_400_000, traded(480), traded(490)),
        (2_405_000, traded(300), traded(700)),
        (2_410_000, traded(150), traded(900)),
    ];
    let chain = chain_of(&rows, &[], &WIRE_ORDER);
    let ltp = SelectionPrice::Ltp;
    let lte = StrikeRule::PremiumLte {
        threshold_paise: ParamOr::Literal(500),
    };
    let gte = StrikeRule::PremiumGte {
        threshold_paise: ParamOr::Literal(480),
    };
    let range = StrikeRule::PremiumRange {
        lower_paise: ParamOr::Literal(200),
        upper_paise: ParamOr::Literal(500),
    };
    for side in [OptionSide::Ce, OptionSide::Pe] {
        assert_eq!(
            picked(&chain, &closest(500), side, ltp, false),
            Ok(2_400_000)
        );
        assert_eq!(picked(&chain, &lte, side, ltp, false), Ok(2_400_000));
    }
    assert_eq!(
        picked(&chain, &closest(500), OptionSide::Ce, ltp, true),
        Ok(2_405_000)
    );
    assert_eq!(
        picked(&chain, &closest(500), OptionSide::Pe, ltp, true),
        Ok(2_395_000)
    );
    assert_eq!(
        picked(&chain, &lte, OptionSide::Ce, ltp, true),
        Ok(2_405_000)
    );
    assert_eq!(
        picked(&chain, &lte, OptionSide::Pe, ltp, true),
        Ok(2_395_000)
    );
    assert_eq!(
        picked(&chain, &range, OptionSide::Pe, ltp, true),
        Ok(2_395_000)
    );
    assert_eq!(
        picked(&chain, &gte, OptionSide::Ce, ltp, true),
        Err(Unresolved::NoStrike)
    );
    assert_eq!(
        picked(&chain, &gte, OptionSide::Ce, ltp, false),
        Ok(2_400_000)
    );
}
