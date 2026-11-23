use crate::cli::{Command, LegArg, SpanArgs, UsageError, parse};
use ssp_core::results::trades::OptionType;
use ssp_core::span::name::Kind;
use ssp_core::span::table::Contract;
use std::path::PathBuf;
use time::macros::date;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

fn span(line: &str) -> Result<SpanArgs, UsageError> {
    match parse(words(line))? {
        Command::CheckSpan(args) => Ok(args),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_folder_alone_is_every_stored_day() {
    let expected = SpanArgs {
        span: PathBuf::from("/span"),
        from: None,
        to: None,
        kind: None,
        legs: Vec::new(),
    };
    assert_eq!(span("check span --span /span"), Ok(expected));
}

#[test]
fn a_book_is_its_legs_each_a_contract_and_signed_units() {
    let line = "check span --span /span --from 2026-11-05 --to 2026-11-05 --kind i1 \
                --leg NIFTY:2026-11-09:23950:CE:-65 --leg NIFTY:2026-11-09:22550.50:PE:65 \
                --leg M&M:2026-11-23:FUT:200";
    let args = span(line).unwrap();
    assert_eq!(args.kind, Some(Kind::BeginOfDay));
    assert_eq!(args.from, Some(date!(2026 - 11 - 05)));
    let option = |side, strike, units| LegArg {
        underlying: "NIFTY".to_string(),
        contract: Contract::Option {
            expiry: date!(2026 - 11 - 09),
            side,
            strike,
        },
        units,
    };
    let future = LegArg {
        underlying: "M&M".to_string(),
        contract: Contract::Future {
            expiry: date!(2026 - 11 - 23),
        },
        units: 200,
    };
    assert_eq!(
        args.legs,
        [
            option(OptionType::Ce, 2_395_000, -65),
            option(OptionType::Pe, 2_255_050, 65),
            future
        ]
    );
}

#[test]
fn a_leg_that_names_no_contract_or_no_units_is_refused_as_it_was_typed() {
    for leg in [
        "NIFTY",
        "NIFTY:2026-11-09:23950:CE",
        "NIFTY:2026-11-09:23950:CE:0",
        "NIFTY:2026-11-09:23950:CE:lots",
        "NIFTY:2026-11-31:23950:CE:-65",
        "NIFTY:2026-11-09:23950.005:CE:-65",
        "NIFTY:2026-11-09:0:CE:-65",
        "NIFTY:2026-11-09:23950:C:-65",
        ":2026-11-09:23950:CE:-65",
        "NIFTY:2026-11-23:XX:65",
    ] {
        let refused = span(&format!("check span --span /span --leg {leg}"));
        assert_eq!(refused, Err(UsageError::BadLeg(leg.to_string())), "{leg}");
    }
}

#[test]
fn no_folder_an_unknown_kind_and_a_range_that_runs_backwards_are_refused() {
    assert_eq!(span("check span"), Err(UsageError::MissingSpan));
    assert_eq!(
        span("check span --span /span --kind i6"),
        Err(UsageError::BadKind("i6".to_string()))
    );
    assert!(matches!(
        span("check span --span /span --from 2026-11-06 --to 2026-11-05"),
        Err(UsageError::FromAfterTo { .. })
    ));
    assert_eq!(
        span("check span --span /a --span /b"),
        Err(UsageError::Repeated("--span"))
    );
    assert_eq!(
        span("check span --span /a --tables /b"),
        Err(UsageError::UnknownFlag("--tables".to_string()))
    );
}
