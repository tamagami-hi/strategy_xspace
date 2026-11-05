use super::*;
use time::macros::date;

const ALL: [&str; 20] = [
    "--archive",
    "a",
    "--registry",
    "r",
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
        registry: PathBuf::from("r"),
        admin: PathBuf::from("rows.json"),
        strategy: PathBuf::from("a.json"),
        from: date!(2026 - 10 - 19),
        to: date!(2026 - 10 - 28),
        out: PathBuf::from("o"),
        adjustment: Some(PathBuf::from("vix.json")),
        data: Some(PathBuf::from("d")),
        cache: Some(PathBuf::from("c")),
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
        "--registry",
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
