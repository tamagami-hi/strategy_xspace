use super::*;

fn members(value: Value) -> Vec<&'static str> {
    let refused = RunCandles::parse(&value).unwrap_err();
    refused.iter().map(|refusal| refusal.member).collect()
}

#[test]
fn every_path_and_iv_form_parses_by_the_cores_own_name_and_is_stored_as_given() {
    let paths = [
        ("adverse", PathOrder::Adverse),
        ("low_first", PathOrder::LowFirst),
        ("high_first", PathOrder::HighFirst),
    ];
    let forms = [
        (json!("fyers"), Some(IvForm::Fyers)),
        (json!("black76"), Some(IvForm::Black76)),
        (json!("black76_frames"), Some(IvForm::Black76Frames)),
        (Value::Null, None),
    ];
    for (name, path) in paths {
        for (named, iv) in forms.clone() {
            let given = json!({ "path": name, "slippage_paise": 50, "iv": named });
            let parsed = RunCandles::parse(&given).unwrap();
            let want = RunCandles {
                path,
                slippage_paise: 50,
                iv,
                prefer: None,
            };
            assert_eq!(parsed, want, "{given}");
            assert_eq!(parsed.stored(), given);
        }
    }
}

#[test]
fn a_missing_iv_is_none_and_a_slippage_of_zero_is_kept() {
    let parsed = RunCandles::parse(&json!({ "path": "adverse", "slippage_paise": 0 })).unwrap();
    assert_eq!((parsed.slippage_paise, parsed.iv), (0, None));
}

#[test]
fn no_member_takes_a_default_and_each_refusal_names_its_member() {
    assert_eq!(members(json!({})), [PATH, SLIPPAGE]);
    assert_eq!(members(json!("adverse")), [PATH, SLIPPAGE]);
    assert_eq!(
        members(json!({ "path": "zigzag", "slippage_paise": 50 })),
        [PATH]
    );
    for slippage in [
        json!(-1),
        json!(0.5),
        json!("50"),
        json!(4_294_967_296_u64),
        Value::Null,
    ] {
        let given = json!({ "path": "adverse", "slippage_paise": slippage });
        assert_eq!(members(given), [SLIPPAGE], "{slippage}");
    }
    for form in ["vix", "black76_frame", "Black76_frames"] {
        let unknown_form = json!({ "path": "adverse", "slippage_paise": 0, "iv": form });
        assert_eq!(members(unknown_form), [IV], "{form}");
    }
}

#[test]
fn the_run_on_candles_carries_the_root_and_every_member() {
    let candles = RunCandles {
        path: PathOrder::HighFirst,
        slippage_paise: 75,
        iv: Some(IvForm::Black76),
        prefer: None,
    };
    let root = Path::new("/srv/candles");
    let want = CandleRun {
        root,
        path: PathOrder::HighFirst,
        slippage_paise: 75,
        iv: Some(IvForm::Black76),
        dhan: None,
    };
    assert_eq!(candles.on(root, None), want);
}

#[test]
fn a_hybrid_run_s_first_type_is_kept_and_a_stored_run_without_it_ran_seconds_first() {
    for prefer in Prefer::ALL {
        let given =
            json!({ "path": "adverse", "slippage_paise": 0, "iv": null, "prefer": prefer.name() });
        let parsed = RunCandles::parse(&given).unwrap();
        assert_eq!((parsed.prefer, parsed.first()), (Some(prefer), prefer));
        assert_eq!(parsed.stored(), given);
    }
    let older = RunCandles::parse(&json!({ "path": "adverse", "slippage_paise": 0 })).unwrap();
    assert_eq!((older.prefer, older.first()), (None, Prefer::Seconds));
    let unknown = json!({ "path": "adverse", "slippage_paise": 0, "prefer": "hybrid" });
    assert_eq!(members(unknown), [PREFER]);
}

#[test]
fn colour_is_refused_as_withdrawn_and_a_stored_colour_runs_adverse() {
    let given = json!({ "path": "colour", "slippage_paise": 50, "iv": null });
    let refused = RunCandles::parse(&given).unwrap_err();
    let named: Vec<_> = refused
        .iter()
        .map(|refusal| (refusal.member, refusal.problem))
        .collect();
    assert_eq!(named, [(PATH, PATH_WITHDRAWN)]);
    let unknown = RunCandles::parse(&json!({ "path": "zigzag", "slippage_paise": 50 }));
    assert_eq!(unknown.unwrap_err()[0].problem, PATH_NAMES);
    let stored = RunCandles::parse_stored(&given).unwrap();
    assert_eq!(
        (stored.path, stored.slippage_paise),
        (PathOrder::Adverse, 50)
    );
    assert_eq!(stored_path_named("colour"), Some(PathOrder::Adverse));
    assert_eq!(stored_path_named("adverse"), Some(PathOrder::Adverse));
    assert_eq!(stored_path_named("zigzag"), None);
}
