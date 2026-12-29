use super::*;
use crate::run_candles::RunCandles;
use ssp_core::backtest::Prefer;
use ssp_core::candles::delta::DeltaForm;
use ssp_core::candles::iv::IvForm;
use ssp_core::candles::path::PathOrder;
use time::macros::date;

const ALL: [&str; 18] = [
    "--archive",
    "a",
    "--admin",
    "rows.json",
    "--strategy",
    "a.json",
    "--from",
    "2026-10-19",
    "--to",
    "2026-10-28",
    "--out",
    "o",
    "--adjustment",
    "vix.json",
    "--data",
    "d",
    "--cache",
    "c",
];

fn run_with(flags: &[&str]) -> Result<Command, UsageError> {
    let mut all = vec!["check".to_string(), "run".to_string()];
    all.extend(flags.iter().map(|flag| flag.to_string()));
    parse(all)
}

fn without(flag: &str) -> Vec<&'static str> {
    let at = ALL.iter().position(|each| *each == flag).unwrap();
    let mut kept = ALL.to_vec();
    kept.drain(at..at + 2);
    kept
}

#[test]
fn check_run_takes_every_flag_and_the_adjustment_is_optional() {
    let every = RunArgs {
        archive: PathBuf::from("a"),
        admin: PathBuf::from("rows.json"),
        strategy: PathBuf::from("a.json"),
        from: date!(2026 - 10 - 19),
        to: date!(2026 - 10 - 28),
        out: PathBuf::from("o"),
        adjustment: Some(PathBuf::from("vix.json")),
        data: Some(PathBuf::from("d")),
        cache: Some(PathBuf::from("c")),
        candles: None,
        hybrid: false,
        attribution: false,
    };
    assert_eq!(run_with(&ALL), Ok(Command::CheckRun(every.clone())));
    let mut reversed: Vec<&str> = Vec::new();
    for pair in ALL.chunks(2).rev() {
        reversed.extend_from_slice(pair);
    }
    assert_eq!(run_with(&reversed), Ok(Command::CheckRun(every.clone())));
    let base_only = RunArgs {
        adjustment: None,
        ..every
    };
    assert_eq!(
        run_with(&without("--adjustment")),
        Ok(Command::CheckRun(base_only))
    );
}

#[test]
fn check_run_names_each_flag_it_misses() {
    for flag in [
        "--archive",
        "--admin",
        "--strategy",
        "--from",
        "--to",
        "--out",
    ] {
        let refused = run_with(&without(flag));
        assert_eq!(refused, Err(UsageError::MissingRunFlag(flag)), "{flag}");
    }
    assert_eq!(
        UsageError::MissingRunFlag("--strategy").to_string(),
        "check run needs --strategy"
    );
}

#[test]
fn check_run_refuses_the_retired_registry_flag() {
    let mut flags = ALL.to_vec();
    flags.extend(["--registry", "r"]);
    assert_eq!(
        run_with(&flags),
        Err(UsageError::UnknownFlag("--registry".to_string()))
    );
}

#[test]
fn check_run_refuses_a_repeated_or_unknown_flag_a_bad_date_and_a_backward_range() {
    let refused = |extra: &[&str]| {
        let mut all = without("--adjustment");
        all.extend_from_slice(extra);
        run_with(&all)
    };
    assert_eq!(refused(&["--out", "p"]), Err(UsageError::Repeated("--out")));
    assert_eq!(
        refused(&["--underlying", "NIFTY"]),
        Err(UsageError::UnknownFlag("--underlying".to_string()))
    );
    assert_eq!(
        refused(&["--adjustment"]),
        Err(UsageError::MissingValue("--adjustment"))
    );
    let mut bad_date = without("--to");
    bad_date.extend_from_slice(&["--to", "2026-10-32"]);
    assert_eq!(
        run_with(&bad_date),
        Err(UsageError::BadDate {
            flag: "--to",
            value: "2026-10-32".to_string()
        })
    );
    let mut backward = without("--to");
    backward.extend_from_slice(&["--to", "2026-10-18"]);
    assert_eq!(
        run_with(&backward),
        Err(UsageError::FromAfterTo {
            from: date!(2026 - 10 - 19),
            to: date!(2026 - 10 - 18)
        })
    );
}

#[test]
fn the_usage_line_names_check_run_and_its_flags() {
    for flag in ["check run", "--strategy", "--out", "--adjustment"] {
        assert!(USAGE.contains(flag), "{flag}");
    }
}

#[test]
fn check_run_takes_attribution_once_and_it_takes_no_value() {
    let mut flags = ALL.to_vec();
    flags.push("--attribution");
    let Ok(Command::CheckRun(args)) = run_with(&flags) else {
        panic!("{flags:?} did not parse");
    };
    assert!(args.attribution);
    flags.push("--attribution");
    assert_eq!(run_with(&flags), Err(UsageError::Repeated("--attribution")));
}

fn with_candles(extra: &[&str]) -> Result<Command, UsageError> {
    let mut flags = ALL.to_vec();
    flags.extend_from_slice(extra);
    run_with(&flags)
}

fn candles_of(command: Result<Command, UsageError>) -> Option<CandleArgs> {
    match command {
        Ok(Command::CheckRun(args)) => args.candles,
        other => panic!("not a run: {other:?}"),
    }
}

#[test]
fn check_run_takes_a_candle_root_with_its_path_slippage_and_iv() {
    let given = [
        "--candles",
        "k",
        "--path",
        "low_first",
        "--slippage-paise",
        "50",
    ];
    let want = CandleArgs {
        root: PathBuf::from("k"),
        candles: RunCandles {
            path: PathOrder::LowFirst,
            slippage_paise: 50,
            iv: None,
            delta: DeltaForm::Black76,
            entry_iv: None,
            prefer: None,
        },
    };
    assert_eq!(candles_of(with_candles(&given)), Some(want.clone()));
    let mut with_iv = given.to_vec();
    with_iv.extend_from_slice(&["--iv", "fyers"]);
    let fyers = CandleArgs {
        candles: RunCandles {
            iv: Some(IvForm::Fyers),
            ..want.candles
        },
        ..want
    };
    assert_eq!(candles_of(with_candles(&with_iv)), Some(fyers));
    let mut every_frame = given.to_vec();
    every_frame.extend_from_slice(&["--iv", "black76_frames"]);
    let framed = candles_of(with_candles(&every_frame)).unwrap();
    assert_eq!(framed.candles.iv, Some(IvForm::Black76Frames));
    assert!(USAGE.contains("--iv <fyers|black76|black76_frames>"));
}

#[test]
fn check_run_decides_on_black76_unless_delta_names_fyers() {
    let given = [
        "--candles",
        "k",
        "--path",
        "adverse",
        "--slippage-paise",
        "0",
    ];
    let ours = candles_of(with_candles(&given)).unwrap();
    assert_eq!(ours.candles.delta, DeltaForm::Black76);
    let theirs = candles_of(with_candles(&[&given[..], &["--delta", "fyers"]].concat()));
    assert_eq!(theirs.unwrap().candles.delta, DeltaForm::Fyers);
    let named = candles_of(with_candles(
        &[&given[..], &["--delta", "black76"]].concat(),
    ));
    assert_eq!(named.unwrap().candles.delta, DeltaForm::Black76);
    assert!(USAGE.contains("[--delta <black76|fyers>]"));
    let rootless = with_candles(&[
        "--path",
        "adverse",
        "--slippage-paise",
        "0",
        "--delta",
        "fyers",
    ]);
    assert_eq!(rootless, Err(UsageError::MissingRunFlag("--candles")));
}

#[test]
fn a_candle_run_takes_no_default_and_no_attribution() {
    let root = ["--candles", "k"];
    assert_eq!(
        with_candles(&[&root[..], &["--slippage-paise", "50"]].concat()),
        Err(UsageError::MissingRunFlag("--path"))
    );
    assert_eq!(
        with_candles(&[&root[..], &["--path", "adverse"]].concat()),
        Err(UsageError::MissingRunFlag("--slippage-paise"))
    );
    assert_eq!(
        with_candles(&["--path", "adverse", "--slippage-paise", "50"]),
        Err(UsageError::MissingRunFlag("--candles"))
    );
    let named = [
        "--candles",
        "k",
        "--path",
        "adverse",
        "--slippage-paise",
        "50",
    ];
    for (flag, value) in [
        ("--path", "zigzag"),
        ("--slippage-paise", "-1"),
        ("--slippage-paise", "0.5"),
        ("--iv", "vix"),
        ("--delta", "ours"),
    ] {
        let mut flags = named.to_vec();
        let at = flags.iter().position(|each| *each == flag);
        match at {
            Some(at) => flags[at + 1] = value,
            None => flags.extend_from_slice(&[flag, value]),
        }
        let refused = UsageError::BadStoreValue {
            flag,
            value: value.to_string(),
        };
        assert_eq!(with_candles(&flags), Err(refused), "{flag} {value}");
    }
    let mut attributed = named.to_vec();
    attributed.push("--attribution");
    assert_eq!(
        with_candles(&attributed),
        Err(UsageError::AttributionOnCandles)
    );
    for flag in ["--candles", "--path", "--slippage-paise", "--iv", "--delta"] {
        assert!(USAGE.contains(flag), "{flag}");
    }
}

#[test]
fn check_run_takes_hybrid_once_and_only_with_a_candle_root() {
    let named = [
        "--candles",
        "k",
        "--path",
        "adverse",
        "--slippage-paise",
        "50",
        "--hybrid",
    ];
    let Ok(Command::CheckRun(args)) = with_candles(&named) else {
        panic!("{named:?} did not parse");
    };
    assert!(args.hybrid && args.candles.is_some());
    let Ok(Command::CheckRun(args)) = with_candles(&named[..6]) else {
        panic!("{named:?} did not parse");
    };
    assert!(!args.hybrid);
    let mut twice = named.to_vec();
    twice.push("--hybrid");
    assert_eq!(with_candles(&twice), Err(UsageError::Repeated("--hybrid")));
    assert_eq!(
        with_candles(&["--hybrid"]),
        Err(UsageError::MissingRunFlag("--candles"))
    );
    assert!(USAGE.contains("[--hybrid [--minutes-first]]"));
}

#[test]
fn check_run_names_the_type_a_hybrid_run_takes_first() {
    let named = [
        "--candles",
        "k",
        "--path",
        "adverse",
        "--slippage-paise",
        "50",
        "--hybrid",
    ];
    let first = |flags: &[&str]| candles_of(with_candles(flags)).map(|on| on.candles.prefer);
    assert_eq!(first(&named), Some(Some(Prefer::Seconds)));
    assert_eq!(
        first(&[&named[..], &["--minutes-first"]].concat()),
        Some(Some(Prefer::Minutes))
    );
    assert_eq!(first(&named[..6]), Some(None));
    assert_eq!(
        with_candles(&[&named[..6], &["--minutes-first"]].concat()),
        Err(UsageError::MissingRunFlag("--hybrid"))
    );
}
