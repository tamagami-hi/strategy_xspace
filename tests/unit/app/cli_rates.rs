use crate::cli::{Command, RatesArgs, UsageError, parse};
use std::path::PathBuf;

fn rates(line: &str) -> Result<RatesArgs, UsageError> {
    match parse(line.split_whitespace().map(str::to_string))? {
        Command::CheckRates(args) => Ok(args),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_folder_and_the_table_are_both_needed() {
    let expected = RatesArgs {
        rates: PathBuf::from("/data/rates"),
        admin: PathBuf::from("rows.json"),
    };
    assert_eq!(
        rates("check rates --admin rows.json --rates /data/rates"),
        Ok(expected)
    );
    assert_eq!(
        rates("check rates --rates /r"),
        Err(UsageError::MissingRatesFlag("--admin"))
    );
    assert_eq!(
        rates("check rates --admin a"),
        Err(UsageError::MissingRatesFlag("--rates"))
    );
    assert_eq!(
        rates("check rates --rates /r --rates /s"),
        Err(UsageError::Repeated("--rates"))
    );
    let unknown = rates("check rates --rates /r --admin a --data /d");
    assert_eq!(unknown, Err(UsageError::UnknownFlag("--data".to_string())));
}
