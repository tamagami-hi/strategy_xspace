use super::*;

fn levels(version: Option<u64>) -> Published {
    Published {
        version,
        ..Published::told("levels", json!({}))
    }
}

fn fill(sent: Option<u64>) -> Published {
    Published {
        sent,
        ..Published::told("fill", json!({}))
    }
}

#[test]
fn an_event_what_was_sent_holds_is_held_and_a_newer_or_untold_one_is_not() {
    let through = Through {
        levels: 3,
        history: 7,
    };
    assert!(held_already(&levels(Some(3)), through));
    assert!(held_already(&levels(Some(1)), through));
    assert!(!held_already(&levels(Some(4)), through));
    assert!(!held_already(&levels(None), through));
    assert!(held_already(&fill(Some(7)), through));
    assert!(!held_already(&fill(Some(8)), through));
    assert!(!held_already(&Published::told("state", json!({})), through));
    assert!(!held_already(&levels(Some(1)), Through::default()));
}
