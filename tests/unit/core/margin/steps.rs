use crate::margin::store::{Store, amounts, days, held, peak, read_day, read_days, spans};
use crate::margin::support::{ATM, LOT, MONTHLY, short_straddle, wings};
use crate::results::fills::FillReason;
use crate::results::trades::Trade;
use crate::span::name::Kind;
use crate::span::support::{BEGIN_OF_DAY, DAY, call, put};
use crate::span::table::Contract;
use time::macros::{date, time};
use time::{Date, Time};

const NEXT_DAY: Date = date!(2026 - 11 - 05);
const ENTRY: Time = time!(09:20);
const STRADDLE_SPAN: i64 = 15_606_500;
const STRADDLE_ELM: i64 = 6_240_000;
const CONDOR_SPAN: i64 = 9_002_500;
const WORSE_SPAN: i64 = 16_256_500;

fn price(contract: &Contract) -> i64 {
    match contract {
        Contract::Option {
            strike: ATM, side, ..
        } if side.name() == "CE" => 30_000,
        Contract::Option { strike: ATM, .. } => 24_000,
        _ => 2_000,
    }
}

fn straddle(date: Date, at: Time, left: (Date, Time)) -> Vec<Trade> {
    let legs = short_straddle();
    let leg = |(id, (contract, quantity)): (u32, (Contract, i64))| {
        let price = price(&contract);
        let exit = Some((left.0, left.1, price));
        held(id, contract, quantity, (date, at, price), exit)
    };
    (1..).zip(legs).map(leg).collect()
}

fn condor(date: Date, straddle_left: Time, wings_left: Time) -> Vec<Trade> {
    let mut trades = straddle(date, ENTRY, (date, straddle_left));
    for (id, (contract, quantity)) in (3..).zip(wings()) {
        let exit = Some((date, wings_left, 1_500));
        trades.push(held(id, contract, quantity, (date, ENTRY, 2_000), exit));
    }
    trades
}

fn worse() -> String {
    BEGIN_OF_DAY.replace(
        "<a>-2100.00</a><a>-2095.00</a>",
        "<a>-2200.00</a><a>-2195.00</a>",
    )
}

#[test]
fn exiting_a_hedge_first_raises_the_margin_at_that_fill() {
    let store = Store::new();
    store.whole_day(DAY);
    let trades = condor(DAY, time!(10:00:05), time!(10:00));
    let day = read_day(&store, &trades, DAY);
    let total = STRADDLE_SPAN + STRADDLE_ELM;
    let expected = [STRADDLE_SPAN, STRADDLE_ELM, 0, total].map(Some);
    assert_eq!(amounts(&day), expected);
    assert_eq!(peak(&day, DAY), time!(10:00));
    let trades = condor(DAY, time!(10:00), time!(10:00:05));
    let day = read_day(&store, &trades, DAY);
    assert_eq!(day.m_t, Some(CONDOR_SPAN + STRADDLE_ELM));
    assert_eq!(peak(&day, DAY), ENTRY);
}

#[test]
fn legs_that_fill_in_one_second_are_margined_once_after_all_of_them() {
    let store = Store::new();
    store.whole_day(DAY);
    let day = read_day(&store, &condor(DAY, time!(10:00), time!(10:00)), DAY);
    let total = CONDOR_SPAN + STRADDLE_ELM;
    assert_eq!(
        amounts(&day),
        [CONDOR_SPAN, STRADDLE_ELM, 0, total].map(Some)
    );
    assert_eq!(peak(&day, DAY), ENTRY);
}

#[test]
fn a_held_book_s_margin_moves_at_a_new_file_with_no_fill() {
    let store = Store::new();
    store.whole_day(DAY);
    store.span_of(
        DAY,
        Kind::Intraday2,
        "202611041102",
        "2026-11-04T11:05",
        &worse(),
    );
    store.span(DAY, Kind::Intraday3, "202611041231", "2026-11-04T12:33");
    let trades = straddle(DAY, ENTRY, (DAY, time!(15:00)));
    let day = read_day(&store, &trades, DAY);
    assert_eq!((day.span, day.elm), (Some(WORSE_SPAN), Some(STRADDLE_ELM)));
    assert_eq!(day.m_t, Some(WORSE_SPAN + STRADDLE_ELM));
    assert_eq!(peak(&day, DAY), time!(11:06));
    assert_eq!(
        spans(&day),
        [
            "nsccl.20261104.i1",
            "nsccl.20261104.i2",
            "nsccl.20261104.i3"
        ]
    );
    let others = day
        .files
        .iter()
        .filter(|read| !read.file.starts_with("nsccl"));
    let others: Vec<&str> = others.map(|read| read.file.as_str()).collect();
    assert_eq!(
        others,
        ["F_AEL_OPT_CONTRACTS_04112026.csv.gz", "ael_04112026.csv"]
    );
    assert!(day.files.iter().all(|read| read.sha256.is_some()));
    assert!(!day.prior_eod && day.unknown.is_empty());
}

#[test]
fn a_carried_position_is_valued_on_each_day_s_own_file_from_its_open() {
    let store = Store::new();
    store.whole_day(DAY);
    store.whole_day(NEXT_DAY);
    let text = worse();
    store.span_of(
        NEXT_DAY,
        Kind::Intraday2,
        "202611051102",
        "2026-11-05T11:05",
        &text,
    );
    let trades = straddle(DAY, time!(15:00), (NEXT_DAY, time!(11:30)));
    let read = read_days(&store, &trades, &days(&[DAY, NEXT_DAY]));
    assert_eq!(read[0].m_t, Some(STRADDLE_SPAN + STRADDLE_ELM));
    assert_eq!(peak(&read[0], DAY), time!(15:00));
    assert_eq!(read[1].m_t, Some(WORSE_SPAN + STRADDLE_ELM));
    assert_eq!(peak(&read[1], NEXT_DAY), time!(11:06));
    let trades = straddle(DAY, time!(15:00), (NEXT_DAY, time!(10:00)));
    let read = read_days(&store, &trades, &days(&[DAY, NEXT_DAY]));
    assert_eq!(read[1].m_t, Some(STRADDLE_SPAN + STRADDLE_ELM));
    assert_eq!(peak(&read[1], NEXT_DAY), time!(09:15));
    assert_eq!(read[1].premium, Some(0));
    assert_eq!(spans(&read[1]), ["nsccl.20261105.i1"]);
}

#[test]
fn the_net_premium_payable_nets_through_the_day_at_fill_prices() {
    let store = Store::new();
    store.whole_day(DAY);
    let at = |time, price| (DAY, time, price);
    let buy = |id, contract, entry, exit| held(id, contract, LOT, entry, Some(exit));
    let trades = [
        buy(
            1,
            call(MONTHLY, ATM),
            at(ENTRY, 30_000),
            at(time!(10:00), 32_000),
        ),
        buy(
            2,
            put(MONTHLY, ATM),
            at(time!(09:25), 24_000),
            at(time!(11:00), 20_000),
        ),
    ];
    let day = read_day(&store, &trades, DAY);
    assert_eq!(amounts(&day), [0, 0, 65 * 54_000, 65 * 54_000].map(Some));
    assert_eq!(peak(&day, DAY), time!(09:25));
    let after = [
        buy(
            1,
            call(MONTHLY, ATM),
            at(ENTRY, 30_000),
            at(time!(09:24), 32_000),
        ),
        trades[1].clone(),
    ];
    let day = read_day(&store, &after, DAY);
    assert_eq!(day.premium, Some(65 * 30_000));
    assert_eq!(peak(&day, DAY), ENTRY);
}

#[test]
fn a_trade_closed_at_a_loss_still_owes_its_net_premium_when_flat() {
    let store = Store::new();
    store.whole_day(DAY);
    let exit = Some((DAY, ENTRY, 25_000));
    let trade = held(1, call(MONTHLY, ATM), LOT, (DAY, ENTRY, 30_000), exit);
    let day = read_day(&store, &[trade], DAY);
    assert_eq!(amounts(&day), [0, 0, 65 * 5_000, 65 * 5_000].map(Some));
    assert_eq!(spans(&day), Vec::<&str>::new());
}

#[test]
fn a_settlement_is_not_an_option_sold_or_bought() {
    let store = Store::new();
    store.whole_day(DAY);
    let exit = Some((DAY, ENTRY, 10_000));
    let bought = held(1, call(MONTHLY, ATM), LOT, (DAY, ENTRY, 30_000), exit);
    let settled = Trade {
        exit_reason: FillReason::Expiry,
        ..bought.clone()
    };
    assert_eq!(read_day(&store, &[bought], DAY).premium, Some(65 * 20_000));
    assert_eq!(read_day(&store, &[settled], DAY).premium, Some(65 * 30_000));
}

#[test]
fn yesterday_s_premium_is_not_payable_today() {
    let store = Store::new();
    store.whole_day(DAY);
    store.whole_day(NEXT_DAY);
    let exit = Some((NEXT_DAY, time!(10:00), 29_000));
    let trade = held(1, call(MONTHLY, ATM), LOT, (DAY, ENTRY, 30_000), exit);
    let read = read_days(&store, &[trade], &days(&[DAY, NEXT_DAY]));
    assert_eq!(read[0].m_t, Some(65 * 30_000));
    assert_eq!(amounts(&read[1]), [Some(0); 4]);
    assert_eq!(peak(&read[1], NEXT_DAY), time!(09:15));
}

#[test]
fn a_flat_day_has_no_row_and_a_trade_of_another_day_is_not_in_it() {
    let store = Store::new();
    store.whole_day(DAY);
    let trades = straddle(DAY, ENTRY, (DAY, time!(10:00)));
    let read = read_days(&store, &trades, &days(&[DAY, NEXT_DAY]));
    assert_eq!(read.iter().map(|day| day.date).collect::<Vec<_>>(), [DAY]);
}

#[test]
fn an_option_left_open_is_not_held_past_its_expiry() {
    let store = Store::new();
    let expiry = date!(2026 - 11 - 05);
    let open = held(1, call(expiry, ATM), -LOT, (DAY, ENTRY, 20_000), None);
    let dates = [DAY, NEXT_DAY, date!(2026 - 11 - 06)];
    let read = read_days(&store, &[open], &days(&dates));
    let read: Vec<Date> = read.iter().map(|day| day.date).collect();
    assert_eq!(read, [DAY, NEXT_DAY]);
}
