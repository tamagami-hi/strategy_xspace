use super::*;

const WHOLE: [&str; 19] = [
    "check",
    "store",
    "--archive",
    "/a",
    "--cache",
    "/c",
    "--underlying",
    "NIFTY",
    "--from",
    "2026-10-29",
    "--to",
    "2026-10-30",
    "--capacity",
    "1024",
    "--codec",
    "lz4",
    "--orientation",
    "security",
    "--limit-mib",
];

fn parsed(extra: &[&str]) -> Result<Command, UsageError> {
    parse(
        WHOLE
            .iter()
            .chain(extra)
            .map(|word| word.to_string())
            .collect::<Vec<_>>(),
    )
}

#[test]
fn every_flag_is_read_into_its_field() {
    let Ok(Command::CheckStore(args)) = parsed(&["64"]) else {
        panic!("the command did not parse");
    };
    assert_eq!(args.archive, PathBuf::from("/a"));
    assert_eq!(args.cache, PathBuf::from("/c"));
    assert_eq!(args.underlying.name(), "NIFTY");
    assert_eq!(args.from.to_string(), "2026-10-29");
    assert_eq!(args.to.to_string(), "2026-10-30");
    assert_eq!(
        args.encoding,
        Encoding {
            capacity: 1024,
            orientation: Orientation::SecurityMajor,
            codec: Codec::Lz4,
        }
    );
    assert_eq!(args.limit_mib, 64);
}

#[test]
fn nothing_is_defaulted_and_each_missing_flag_is_named() {
    for at in (2..WHOLE.len()).step_by(2) {
        let mut words: Vec<String> = WHOLE.iter().map(|word| word.to_string()).collect();
        words.push("64".to_string());
        let flag = words[at].clone();
        words.drain(at..at + 2);
        assert!(
            matches!(parse(words), Err(UsageError::MissingStoreFlag(named)) if named == flag),
            "{flag} was not asked for"
        );
    }
}

#[test]
fn a_value_outside_the_candidates_or_the_ceiling_is_refused() {
    assert!(matches!(
        parsed(&["97"]),
        Err(UsageError::BadStoreValue {
            flag: "--limit-mib",
            ..
        })
    ));
    assert!(matches!(
        parsed(&["0"]),
        Err(UsageError::BadStoreValue {
            flag: "--limit-mib",
            ..
        })
    ));
    for (at, flag) in [(13, "--capacity"), (15, "--codec"), (17, "--orientation")] {
        let mut words: Vec<String> = WHOLE.iter().map(|word| word.to_string()).collect();
        words.push("64".to_string());
        words[at] = "nothing".to_string();
        assert!(
            matches!(parse(words), Err(UsageError::BadStoreValue { flag: named, .. }) if named == flag)
        );
    }
}

#[test]
fn a_range_the_wrong_way_round_is_refused() {
    let mut words: Vec<String> = WHOLE.iter().map(|word| word.to_string()).collect();
    words.push("64".to_string());
    words[9] = "2026-11-01".to_string();
    assert!(matches!(parse(words), Err(UsageError::FromAfterTo { .. })));
}

#[test]
fn the_store_needs_no_registry_and_refuses_the_flag() {
    assert!(matches!(
        parsed(&["64", "--registry", "/r"]),
        Err(UsageError::UnknownFlag(flag)) if flag == "--registry"
    ));
}
