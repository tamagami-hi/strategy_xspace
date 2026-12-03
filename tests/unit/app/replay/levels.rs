use super::*;
use ssp_core::backtest::level_book::LevelClock;

const ONE: i128 = 1_000_000_000;

fn def(key: &str, role: LevelRole, unit: LevelUnit, clock: LevelClock) -> LevelDef {
    LevelDef {
        key: key.into(),
        role,
        chart: LevelChart::Leg(0),
        label: key.into(),
        unit,
        clock,
        condition: None,
        part: None,
    }
}

fn defs() -> Vec<LevelDef> {
    vec![
        def(
            "book:mtm",
            LevelRole::Mtm,
            LevelUnit::Paise,
            LevelClock::Second,
        ),
        def(
            "leg:0:stop",
            LevelRole::Stop,
            LevelUnit::Paise,
            LevelClock::Step,
        ),
        def(
            "exit:0:0:live",
            LevelRole::Live,
            LevelUnit::Bool,
            LevelClock::Step,
        ),
    ]
}

fn sent(levels: &SharedLevels, since: LevelsSince, rewound_to: Option<u64>) -> Option<Value> {
    let mut sent = None;
    kept(levels, since, rewound_to, |data, _| sent = Some(data));
    sent
}

fn first() -> LevelsSince {
    LevelsSince {
        defs: Some(defs()),
        seconds: vec![100, 101],
        lines: vec![(0, vec![None, Some(-975.0)])],
        steps: vec![
            LevelStep {
                second: 101,
                key: 1,
                value: Some(13_140 * ONE),
            },
            LevelStep {
                second: 101,
                key: 2,
                value: Some(1),
            },
        ],
        marks: Vec::new(),
    }
}

fn later() -> LevelsSince {
    LevelsSince {
        defs: None,
        seconds: vec![103, 106],
        lines: vec![(0, vec![Some(5_915.123_456), Some(4_875.0)])],
        steps: vec![LevelStep {
            second: 106,
            key: 1,
            value: Some(12_656 * ONE + ONE / 4),
        }],
        marks: vec![(106, LevelMark::Exit { index: 0 })],
    }
}

#[test]
fn the_first_event_is_the_whole_record_with_its_definitions() {
    let shared = SharedLevels::default();
    let data = sent(&shared, first(), None).unwrap();
    assert_eq!(data["from_start"], true);
    assert_eq!(data["from_ts"], 100_000);
    assert_eq!(data["after"], json!([1]));
    assert_eq!(data["lines"]["book:mtm"], json!([null, -975.0]));
    assert_eq!(
        data["steps"],
        json!([
            {"ts": 101_000, "key": "leg:0:stop", "value": 13_140.0},
            {"ts": 101_000, "key": "exit:0:0:live", "value": 1},
        ])
    );
    let defs = data["defs"].as_array().unwrap();
    assert_eq!(defs.len(), 3);
    assert_eq!(defs[1]["role"], "stop");
    assert_eq!(defs[1]["unit"], "paise");
    assert_eq!(defs[1]["chart"], json!({"type": "leg", "leg": 0}));
    assert_eq!(defs[1]["clock"], "step");
    assert!(data.get("rewound_to_ts").is_none());
}

#[test]
fn a_later_event_carries_only_what_came_since_and_the_whole_grows() {
    let shared = SharedLevels::default();
    sent(&shared, first(), None);
    let data = sent(&shared, later(), None).unwrap();
    assert_eq!(data["from_start"], false);
    assert!(data.get("defs").is_none());
    assert_eq!(data["from_ts"], 103_000);
    assert_eq!(data["after"], json!([3]));
    assert_eq!(data["lines"]["book:mtm"], json!([5_915.123_5, 4_875.0]));
    assert_eq!(data["steps"][0]["value"], 12_656.25);
    assert_eq!(
        data["marks"],
        json!([{"ts": 106_000, "kind": "exit", "index": 0}])
    );
    let ((), whole, _) = listened(&shared, || ());
    let whole = whole.unwrap();
    assert_eq!(whole["after"], json!([1, 2, 3]));
    assert_eq!(
        whole["lines"]["book:mtm"],
        json!([null, -975.0, 5_915.123_5, 4_875.0])
    );
    assert_eq!(whole["steps"].as_array().unwrap().len(), 3);
    let quiet = LevelsSince::default();
    assert_eq!(sent(&shared, quiet, None), None);
}

#[test]
fn a_restart_replaces_the_record_and_names_the_second_it_rewound_to() {
    let shared = SharedLevels::default();
    sent(&shared, first(), None);
    sent(&shared, later(), None);
    let data = sent(&shared, first(), Some(101)).unwrap();
    assert_eq!(data["from_start"], true);
    assert_eq!(data["rewound_to_ts"], 101_000);
    assert_eq!(data["after"], json!([1]));
    assert_eq!(held(&shared).as_ref().unwrap().last_second(), Some(101));
}

#[test]
fn marks_name_what_fired_and_why_an_edge_was_spent() {
    let marks = [
        (
            LevelMark::Entry {
                side: 1,
                legs: vec![2, 3],
            },
            json!({"ts": 5_000, "kind": "entry", "side": 1, "legs": [2, 3]}),
        ),
        (
            LevelMark::Spent {
                side: 0,
                why: "leg_open",
            },
            json!({"ts": 5_000, "kind": "spent", "side": 0, "spent": "leg_open"}),
        ),
        (
            LevelMark::Breakout { high: false },
            json!({"ts": 5_000, "kind": "breakout", "side": "low"}),
        ),
    ];
    for (mark, expected) in marks {
        assert_eq!(mark_of(5, &mark), expected);
    }
    let atm = LevelChart::Anchor(Anchor::Option(OptionRef {
        strike: Strike::Exact(2_500_000),
        side: Side::Put,
    }));
    assert_eq!(
        chart_of(&atm),
        json!({"type": "option", "side": "PE", "strike_paise": 2_500_000})
    );
    let condition = LevelChart::Condition("exit:0:0".into());
    assert_eq!(
        chart_of(&condition),
        json!({"type": "condition", "key": "exit:0:0"})
    );
}

#[test]
fn a_line_kept_only_where_it_changed_is_sent_as_its_changes() {
    let mut defs = defs();
    defs.push(def(
        "exit:0:0:right:rung:0",
        LevelRole::Rung,
        LevelUnit::Paise,
        LevelClock::Changes,
    ));
    let since = LevelsSince {
        defs: Some(defs),
        seconds: vec![100, 101, 102],
        lines: vec![
            (0, vec![None, None, None]),
            (3, vec![None, Some(20_322.0), None]),
        ],
        steps: Vec::new(),
        marks: Vec::new(),
    };
    let data = sent(&SharedLevels::default(), since, None).unwrap();
    assert_eq!(
        data["changes"],
        json!({"exit:0:0:right:rung:0": [[1, 20_322]]})
    );
    assert!(data["lines"].get("exit:0:0:right:rung:0").is_none());
    assert_eq!(data["defs"][3]["role"], "rung");
    assert_eq!(data["defs"][3]["clock"], "changes");
}

const SECONDS_GROWN: u64 = 20_000;

fn one_second(second: u64) -> LevelsSince {
    LevelsSince {
        defs: None,
        seconds: vec![second],
        lines: vec![(0, vec![Some(second as f64)])],
        steps: Vec::new(),
        marks: Vec::new(),
    }
}

fn last_ts(data: &Value) -> u64 {
    let gaps = data["after"].as_array().unwrap().iter();
    let after: u64 = gaps.map(|gap| gap.as_u64().unwrap()).sum();
    data["from_ts"].as_u64().unwrap() + after * MILLIS
}

#[test]
fn a_listener_hears_each_event_after_its_copy_and_none_in_it() {
    let shared = SharedLevels::default();
    sent(&shared, first(), None);
    let (events, base) = tokio::sync::broadcast::channel::<Value>(1_024);
    let growing = Arc::clone(&shared);
    let writer = std::thread::spawn(move || {
        for second in 102..102 + SECONDS_GROWN {
            kept(&growing, one_second(second), None, |data, _| {
                events.send(data).expect("a receiver is held");
            });
        }
    });
    let mut heard_next = 0;
    while !writer.is_finished() {
        let (mut heard, whole, _) = listened(&shared, || base.resubscribe());
        let copied = last_ts(&whole.unwrap());
        if let Ok(next) = heard.blocking_recv() {
            assert_eq!(next["from_ts"], copied + MILLIS, "copied to {copied}");
            heard_next += 1;
        }
    }
    writer.join().unwrap();
    assert!(heard_next > 0);
}

#[test]
fn each_event_carries_the_record_s_version_and_a_copy_names_the_one_it_holds() {
    let shared = SharedLevels::default();
    let mut versions = Vec::new();
    let quiet = LevelsSince::default();
    for (since, rewound_to) in [
        (first(), None),
        (later(), None),
        (quiet, None),
        (first(), Some(101)),
    ] {
        kept(&shared, since, rewound_to, |_, version| {
            versions.push(version)
        });
    }
    assert_eq!(versions, [1, 2, 3]);
    let ((), whole, version) = listened(&shared, || ());
    assert_eq!(version, 3);
    assert_eq!(whole.unwrap()["after"], json!([1]));
}
