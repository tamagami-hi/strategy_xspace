use crate::backtest::support::sessions;
use crate::exchange::Exchange;
use crate::margin::store::{
    Store, amounts, days, equity, held, of_underlying, read_day, reasons, spans,
};
use crate::margin::support::{ATM, LOT, MONTHLY};
use crate::margin::unknown::Unknown;
use crate::margin::walk::{Given, MarginError, margin_days};
use crate::results::trades::Trade;
use crate::span::name::Kind;
use crate::span::support::{BEGIN_OF_DAY, CONTRACT_ELM, DAY, call, future, put};
use crate::span::table::Contract;
use std::fs;
use std::sync::atomic::AtomicBool;
use time::macros::{date, time};

const SPAN: i64 = 15_600_000;
const ELM: i64 = 3_120_000;
const NO_FILE: &str = "no_file: no SPAN file was in force for NIFTY";

fn short_of(contract: Contract) -> Vec<Trade> {
    let exit = Some((DAY, time!(10:00), 30_000));
    vec![held(1, contract, -LOT, (DAY, time!(09:20), 30_000), exit)]
}

fn short() -> Vec<Trade> {
    short_of(call(MONTHLY, ATM))
}

fn damaged(store: &Store, file: &str) {
    let path = store.day(DAY).join(file);
    let mut bytes = fs::read(&path).unwrap();
    bytes.push(0);
    fs::write(path, bytes).unwrap();
}

#[test]
fn a_held_day_with_no_file_is_unknown() {
    let store = Store::new();
    fs::create_dir_all(store.published()).unwrap();
    let day = read_day(&store, &short(), DAY);
    assert_eq!(reasons(&day), [NO_FILE]);
    assert_eq!(amounts(&day), [None, None, Some(0), None]);
    assert_eq!(day.peak_second, None);
}

#[test]
fn a_sensex_day_is_unknown_whatever_nse_s_file_holds() {
    let store = Store::new();
    store.whole_day(DAY);
    let trades: Vec<Trade> = short()
        .into_iter()
        .map(|trade| of_underlying(trade, "SENSEX"))
        .collect();
    let day = read_day(&store, &trades, DAY);
    assert_eq!(
        reasons(&day),
        ["no_file: no SPAN file was in force for SENSEX"]
    );
}

#[test]
fn a_refused_file_in_force_makes_the_day_unknown_and_says_why() {
    let store = Store::new();
    let text = BEGIN_OF_DAY.replacen("<cvf>1.00<", "<cvf>2.00<", 1);
    store.span_of(
        DAY,
        Kind::BeginOfDay,
        "202611032225",
        "2026-11-03T22:26",
        &text,
    );
    store.contract_elm(DAY, CONTRACT_ELM);
    let day = read_day(&store, &short(), DAY);
    let why = "the contract value factor of NIFTY is 2.00, and only 1 is modelled";
    assert_eq!(
        reasons(&day),
        [format!("file_refused: nsccl.20261104.i1: {why}")]
    );
    assert_eq!(amounts(&day), [None, None, Some(0), None]);
}

#[test]
fn a_file_whose_bytes_are_not_its_manifest_s_is_refused() {
    let store = Store::new();
    store.whole_day(DAY);
    damaged(&store, "nsccl.20261104.i1.spn.zst");
    let day = read_day(&store, &short(), DAY);
    assert_eq!(day.unknown.len(), 1);
    assert!(reasons(&day)[0].starts_with("file_refused: nsccl.20261104.i1: the file's SHA-256"));
}

#[test]
fn a_refused_file_counts_only_while_it_would_be_in_force() {
    let store = Store::new();
    store.whole_day(DAY);
    store.span(DAY, Kind::Intraday2, "202611041102", "2026-11-04T11:05");
    damaged(&store, "nsccl.20261104.i2.spn.zst");
    store.span(DAY, Kind::Intraday3, "202611041231", "2026-11-04T12:33");
    let between = |entry, exit| {
        let exit = Some((DAY, exit, 30_000));
        let trade = held(1, call(MONTHLY, ATM), -LOT, (DAY, entry, 30_000), exit);
        read_day(&store, &[trade], DAY)
    };
    let before = between(time!(09:20), time!(11:05:59));
    assert_eq!(before.m_t, Some(SPAN + ELM));
    let after = between(time!(12:34), time!(13:00));
    assert_eq!(after.m_t, Some(SPAN + ELM));
    let through = between(time!(09:20), time!(11:07));
    assert_eq!((through.m_t, through.span), (None, None));
    assert!(reasons(&through)[0].starts_with("file_refused: nsccl.20261104.i2"));
}

#[test]
fn a_refused_manifest_makes_the_day_unknown() {
    let store = Store::new();
    store.whole_day(DAY);
    fs::write(store.day(DAY).join("manifest.json"), "{").unwrap();
    let day = read_day(&store, &short(), DAY);
    assert!(reasons(&day)[0].starts_with("file_refused: 2026-11-04/manifest.json: "));
    assert_eq!(day.m_t, None);
}

#[test]
fn a_contract_the_file_does_not_hold_is_named() {
    let store = Store::new();
    store.whole_day(DAY);
    for (contract, spelled) in [
        (call(MONTHLY, 2_405_000), "NIFTY 2026-11-23 24050 CE"),
        (put(MONTHLY, 2_405_050), "NIFTY 2026-11-23 24050.50 PE"),
        (future(date!(2027 - 01 - 25)), "NIFTY 2027-01-25 FUT"),
    ] {
        let day = read_day(&store, &short_of(contract), DAY);
        let reason = format!("contract_missing: {spelled} is not in nsccl.20261104.i1");
        assert_eq!(reasons(&day), [reason]);
        assert_eq!((day.span, day.elm, day.m_t), (None, None, None));
    }
    let trades: Vec<Trade> = short()
        .into_iter()
        .map(|trade| of_underlying(trade, "BANKNIFTY"))
        .collect();
    let day = read_day(&store, &trades, DAY);
    let spelled = "BANKNIFTY 2026-11-23 24000 CE";
    assert_eq!(
        reasons(&day),
        [format!(
            "contract_missing: {spelled} is not in nsccl.20261104.i1"
        )]
    );
}

#[test]
fn one_missing_contract_leaves_the_whole_book_s_span_unknown() {
    let store = Store::new();
    store.whole_day(DAY);
    let mut trades = short();
    let exit = Some((DAY, time!(09:30), 100));
    let missing = call(MONTHLY, 2_605_000);
    trades.push(held(2, missing, LOT, (DAY, time!(09:25), 100), exit));
    let day = read_day(&store, &trades, DAY);
    assert_eq!(day.unknown.len(), 1);
    assert_eq!((day.span, day.m_t, day.peak_second), (None, None, None));
}

#[test]
fn with_no_elm_file_the_span_shows_and_the_margin_does_not() {
    let store = Store::new();
    store.span(DAY, Kind::BeginOfDay, "202611032225", "2026-11-03T22:26");
    let day = read_day(&store, &short(), DAY);
    assert_eq!(amounts(&day), [Some(SPAN), None, Some(0), None]);
    let spelled = "NIFTY 2026-11-23 24000 CE";
    assert_eq!(
        reasons(&day),
        [format!("no_elm: {spelled} has no exposure margin rate")]
    );
    let long = held(
        1,
        call(MONTHLY, ATM),
        LOT,
        (DAY, time!(09:20), 30_000),
        None,
    );
    let day = read_day(&store, &[long], DAY);
    assert_eq!(amounts(&day), [0, 0, 1_950_000, 1_950_000].map(Some));
}

#[test]
fn a_contract_with_no_elm_row_is_named_and_no_other_day_s_rate_is_used() {
    let store = Store::new();
    store.whole_day(date!(2026 - 11 - 03));
    store.span(DAY, Kind::BeginOfDay, "202611032225", "2026-11-03T22:26");
    let without = CONTRACT_ELM.replace("OPTIDX,NIFTY,23-NOV-2026,24000,CE,0,2\r\n", "");
    store.contract_elm(DAY, &without);
    let day = read_day(&store, &short(), DAY);
    assert_eq!(amounts(&day), [Some(SPAN), None, Some(0), None]);
    let spelled = "NIFTY 2026-11-23 24000 CE";
    assert_eq!(
        reasons(&day),
        [format!("no_elm: {spelled} has no exposure margin rate")]
    );
}

#[test]
fn a_refused_elm_file_is_named_and_the_span_still_shows() {
    let store = Store::new();
    store.whole_day(DAY);
    damaged(&store, "F_AEL_OPT_CONTRACTS_04112026.csv.gz");
    let day = read_day(&store, &short(), DAY);
    assert_eq!(amounts(&day), [Some(SPAN), None, Some(0), None]);
    let file = "file_refused: F_AEL_OPT_CONTRACTS_04112026.csv.gz: the file's SHA-256";
    assert!(reasons(&day)[0].starts_with(file), "{:?}", reasons(&day));
}

#[test]
fn an_equity_leg_is_not_in_span() {
    let store = Store::new();
    store.whole_day(DAY);
    let exit = Some((DAY, time!(10:00), 80_000));
    let share = equity(2, "SBIN", (DAY, time!(09:30), 80_000), exit);
    let day = read_day(&store, &[share], DAY);
    assert_eq!(
        reasons(&day),
        ["not_in_span: SBIN is an equity, which SPAN does not margin"]
    );
    assert_eq!(amounts(&day), [None, None, Some(0), None]);
}

#[test]
fn an_exit_with_no_price_leaves_the_premium_unknown_and_the_span_known() {
    let store = Store::new();
    store.whole_day(DAY);
    let unpriced = Trade {
        exit_price: None,
        ..short().remove(0)
    };
    let day = read_day(&store, &[unpriced], DAY);
    assert_eq!(reasons(&day), ["no_price: trade 1 has no exit price"]);
    assert_eq!(amounts(&day), [Some(SPAN), Some(ELM), None, None]);
}

#[test]
fn a_day_with_no_session_row_is_unknown() {
    let store = Store::new();
    store.whole_day(DAY);
    let given = Given {
        trades: &short(),
        days: &days(&[DAY]),
        exchange: Exchange::Nse,
        sessions: &[],
        holidays: &[],
        folder: &store.folder(),
    };
    let walked = margin_days(&given, &mut |_, _| {}, &AtomicBool::new(false)).unwrap();
    let read = walked.days;
    assert_eq!(
        reasons(&read[0]),
        ["no_session: the day has no session hours"]
    );
    assert_eq!(amounts(&read[0]), [None; 4]);
}

#[test]
fn every_reason_has_the_plan_s_code() {
    let underlying = || "NIFTY".to_string();
    let codes = [
        Unknown::NoFile {
            underlying: underlying(),
        },
        Unknown::FileRefused {
            file: underlying(),
            why: underlying(),
        },
        Unknown::Unreadable {
            file: underlying(),
            why: underlying(),
        },
        Unknown::ContractMissing {
            contract: underlying(),
            file: underlying(),
        },
        Unknown::NoElm {
            contract: underlying(),
        },
        Unknown::NotInSpan {
            symbol: underlying(),
        },
        Unknown::NoPrice { trade: 1 },
        Unknown::NoSession,
        Unknown::TooLarge {
            underlying: underlying(),
        },
    ]
    .map(|unknown| unknown.code());
    assert_eq!(
        codes,
        [
            "no_file",
            "file_refused",
            "unreadable",
            "contract_missing",
            "no_elm",
            "not_in_span",
            "no_price",
            "no_session",
            "too_large"
        ]
    );
}

#[test]
fn a_stock_future_in_its_delivery_window_marks_the_day_a_floor() {
    let store = Store::new();
    let before = date!(2026 - 11 - 16);
    let within = date!(2026 - 11 - 17);
    store.whole_day(before);
    let text = BEGIN_OF_DAY.replace("20261117", "20261118");
    store.span_of(
        within,
        Kind::BeginOfDay,
        "202611162225",
        "2026-11-16T22:26",
        &text,
    );
    store.contract_elm(within, CONTRACT_ELM);
    let on = |date, symbol: &str| {
        let exit = Some((date, time!(10:00), 361_000));
        let trade = held(
            1,
            future(MONTHLY),
            -LOT,
            (date, time!(09:20), 361_000),
            exit,
        );
        read_day(&store, &[of_underlying(trade, symbol)], date)
    };
    let held = on(within, "M&M");
    assert!(held.excludes_delivery_margin);
    assert_eq!(held.unknown.len(), 0);
    assert_eq!(held.elm, Some(1_232_715));
    assert!(!on(before, "M&M").excludes_delivery_margin);
    assert!(!on(within, "NIFTY").excludes_delivery_margin);
    assert_eq!(spans(&held), ["nsccl.20261117.i1"]);
}

#[test]
fn a_view_whose_trades_are_of_two_exchanges_is_refused_and_no_session_is_guessed() {
    let store = Store::new();
    store.whole_day(DAY);
    let mixed = [
        short().remove(0),
        of_underlying(
            Trade {
                trade_id: 2,
                ..short().remove(0)
            },
            "SENSEX",
        ),
    ];
    let walked = |trades: &[Trade], exchange: Exchange| {
        let given = Given {
            trades,
            days: &days(&[DAY]),
            exchange,
            sessions: &sessions(),
            holidays: &[],
            folder: &store.folder(),
        };
        margin_days(&given, &mut |_, _| {}, &AtomicBool::new(false))
    };
    for (exchange, trade, found) in [(Exchange::Nse, 2, "BSE"), (Exchange::Bse, 1, "NSE")] {
        let refused = walked(&mixed, exchange);
        let view = exchange.name();
        assert!(
            matches!(&refused, Err(MarginError::Mixed { trade: of, found: is, view: was })
                if *of == trade && *is == found && *was == view),
            "{refused:?}"
        );
    }
    let said = walked(&mixed, Exchange::Nse).unwrap_err().to_string();
    assert_eq!(said, "trade 2 is of BSE, and the view of NSE");
    assert!(walked(&mixed[..1], Exchange::Nse).is_ok());
}

#[test]
fn a_walk_that_is_stopped_or_holds_a_trade_of_no_contract_gives_no_days() {
    let store = Store::new();
    store.whole_day(DAY);
    let (trades, dates) = (short(), days(&[DAY]));
    let nameless = [Trade {
        strike: None,
        ..short().remove(0)
    }];
    let sessions = sessions();
    let folder = store.folder();
    let walked = |trades: &[Trade], stop: bool| {
        let given = Given {
            trades,
            days: &dates,
            exchange: Exchange::Nse,
            sessions: &sessions,
            holidays: &[],
            folder: &folder,
        };
        margin_days(&given, &mut |_, _| {}, &AtomicBool::new(stop))
    };
    assert!(matches!(walked(&trades, true), Err(MarginError::Stopped)));
    assert!(matches!(
        walked(&nameless, false),
        Err(MarginError::Trade(1))
    ));
}
