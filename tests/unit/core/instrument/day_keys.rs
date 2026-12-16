use super::*;

fn key(text: &str) -> InstrumentKey {
    InstrumentKey::parse(text).unwrap()
}

fn spelled(keys: &DayKeys) -> Vec<String> {
    keys.keys().iter().map(ToString::to_string).collect()
}

#[test]
fn slots_follow_first_appearance() {
    let mut builder = DayKeysBuilder::default();
    let met = [
        "IDX:NSE:NIFTY",
        "IDX:NSE:INDIAVIX",
        "OPT:NFO:NIFTY:2026-11-03:2420000:CE",
        "OPT:NFO:NIFTY:2026-11-03:2420000:PE",
        "IDX:NSE:NIFTY",
        "OPT:NFO:NIFTY:2026-11-03:2410000:CE",
        "IDX:NSE:INDIAVIX",
    ];
    let slots: Vec<u32> = met
        .iter()
        .map(|text| builder.slot(key(text)).unwrap())
        .collect();
    assert_eq!(slots, [0, 1, 2, 3, 0, 4, 1]);
    let keys = builder.finish();
    assert_eq!(
        spelled(&keys),
        [
            "IDX:NSE:NIFTY",
            "IDX:NSE:INDIAVIX",
            "OPT:NFO:NIFTY:2026-11-03:2420000:CE",
            "OPT:NFO:NIFTY:2026-11-03:2420000:PE",
            "OPT:NFO:NIFTY:2026-11-03:2410000:CE",
        ]
    );
    assert_eq!(keys.len(), 5);
    assert!(!keys.is_empty());
    assert!(DayKeys::default().is_empty());
}

#[test]
fn a_repeated_key_is_refused() {
    let error = DayKeys::from_keys(vec![
        key("IDX:NSE:NIFTY"),
        key("EQ:NSE:M&M"),
        key("IDX:NSE:NIFTY"),
    ])
    .unwrap_err();
    assert_eq!(
        error,
        DayKeysError::Repeated {
            key: key("IDX:NSE:NIFTY")
        }
    );
    assert_eq!(
        error.to_string(),
        "IDX:NSE:NIFTY appears twice in a source-day's key table"
    );
}

#[test]
fn slot_and_key_answer_each_other() {
    let texts = [
        "SFUT:NFO:M&M:2026-11-25",
        "EQ:NSE:M&M",
        "IDX:NSE:NIFTY",
        "SOPT:NFO:M&M:2026-12-29:350000:CE",
        "FUT:BFO:SENSEX:2026-11-27",
        "IDX:BSE:SENSEX",
    ];
    let keys = DayKeys::from_keys(texts.iter().map(|text| key(text)).collect()).unwrap();
    for (slot, text) in texts.iter().enumerate() {
        let slot = slot as u32;
        assert_eq!(keys.key(slot), Some(key(text)));
        assert_eq!(keys.slot(&key(text)), Some(slot));
    }
    assert_eq!(keys.key(texts.len() as u32), None);
    assert_eq!(keys.slot(&key("EQ:NSE:ABB")), None);
    assert!(keys.heap_bytes() >= texts.len() * (size_of::<InstrumentKey>() + 4));
}
