use super::*;
use crate::whatif::answered::tests::method;
use serde_json::json;

fn laid(words: &str) -> Notes {
    let note = |about, days_left: Option<&[usize]>| Note {
        about,
        days_left: days_left.map(<[usize]>::to_vec),
        words: words.to_string(),
    };
    Notes {
        underlying: "NIFTY".to_string(),
        method: method(),
        notes: vec![
            note(About::FarOptions, Some(&[0, 1])),
            note(About::Paths, None),
        ],
    }
}

fn read(notes: &[u8], method: Method) -> Result<Vec<Note>, String> {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(NOTES_FILE), notes).unwrap();
    Notes::read(folder.path(), Index::Nifty, method)
}

fn bytes(notes: &Notes) -> Vec<u8> {
    serde_json::to_vec(notes).unwrap()
}

#[test]
fn the_notes_beside_the_rule_are_read_as_they_were_written_and_no_file_is_no_note() {
    let written = laid("a made-up sentence");
    assert_eq!(read(&bytes(&written), method()), Ok(written.notes.clone()));
    let told = serde_json::to_value(&written.notes[0]).unwrap();
    let expected =
        json!({"about": "far_options", "days_left": [0, 1], "words": "a made-up sentence"});
    assert_eq!(told, expected);
    let short = json!({"about": "straddle", "words": "for every day"});
    let short: Note = serde_json::from_value(short).unwrap();
    assert_eq!(short.days_left, None, "left out, it holds for every day");
    let empty = tempfile::tempdir().unwrap();
    let none = Notes::read(empty.path(), Index::Nifty, method());
    assert_eq!(none, Ok(Vec::new()));
}

#[test]
fn a_note_on_another_method_or_index_is_not_shown() {
    let written = laid("a made-up sentence");
    let other = Method {
        whole: !method().whole,
        ..method()
    };
    assert_eq!(read(&bytes(&written), other), Ok(Vec::new()));
    let of_a_bank = Notes {
        underlying: "BANKNIFTY".to_string(),
        ..written
    };
    assert_eq!(read(&bytes(&of_a_bank), method()), Ok(Vec::new()));
}

#[test]
fn a_broken_file_too_many_notes_and_words_too_long_or_missing_are_named() {
    let refused = |bytes: &[u8]| read(bytes, method()).unwrap_err();
    assert!(refused(b"{").contains(NOTES_FILE));
    for words in ["", "  ", &"a".repeat(241)] {
        assert!(
            refused(&bytes(&laid(words))).contains("1 to 240"),
            "{words}"
        );
    }
    assert!(read(&bytes(&laid(&"a".repeat(240))), method()).is_ok());
    let mut many = laid("a made-up sentence");
    many.notes = vec![many.notes[0].clone(); 13];
    assert!(refused(&bytes(&many)).contains("at most 12"));
    let mut told = serde_json::to_value(laid("a made-up sentence")).unwrap();
    told["notes"][0]["about"] = json!("the_weather");
    assert!(refused(told.to_string().as_bytes()).contains("the_weather"));
}
