use crate::cli::{CandlesArgs, Command, UsageError, parse};
use std::path::PathBuf;
use time::macros::date;

fn candles(line: &str) -> Result<CandlesArgs, UsageError> {
    match parse(line.split_whitespace().map(str::to_string))? {
        Command::CheckCandles(args) => Ok(args),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_root_alone_is_every_candle_day() {
    let expected = CandlesArgs {
        candles: PathBuf::from("/data/candles"),
        underlying: None,
        from: None,
        to: None,
    };
    assert_eq!(
        candles("check candles --candles /data/candles"),
        Ok(expected)
    );
}

#[test]
fn an_underlying_is_named_by_its_folder_and_the_dates_bound_the_days() {
    let args =
        candles("check candles --candles /c --underlying M&M --from 2024-03-27 --to 2024-03-28")
            .unwrap();
    assert_eq!(args.underlying.as_deref(), Some("M_M"));
    assert_eq!(
        (args.from, args.to),
        (Some(date!(2024 - 03 - 27)), Some(date!(2024 - 03 - 28)))
    );
}

#[test]
fn a_check_without_its_root_or_with_dates_reversed_is_a_usage_error() {
    assert_eq!(candles("check candles"), Err(UsageError::MissingCandles));
    assert_eq!(
        candles("check candles --candles /c --from 2024-03-28 --to 2024-03-27"),
        Err(UsageError::FromAfterTo {
            from: date!(2024 - 03 - 28),
            to: date!(2024 - 03 - 27)
        })
    );
    assert_eq!(
        candles("check candles --candles /c --candles /d"),
        Err(UsageError::Repeated("--candles"))
    );
    assert_eq!(
        candles("check candles --root /c"),
        Err(UsageError::UnknownFlag("--root".to_string()))
    );
}
