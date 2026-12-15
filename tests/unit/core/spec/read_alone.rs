use super::*;
use crate::spec::support::{EXAMPLE_A, example_a};
use crate::spec::validate::validate;
use serde_json::{Value, json};

type Edit = fn(&mut Value);

fn both(edit: impl FnOnce(&mut Value)) -> (Validation, Validation) {
    let mut document = example_a();
    edit(&mut document);
    let text = document.to_string();
    (validate(&text), read_alone(&text))
}

#[test]
fn example_a_reads_alone_as_it_validates() {
    let read = read_alone(EXAMPLE_A);
    assert_eq!(read.issues, []);
    assert_eq!(read.document, validate(EXAMPLE_A).document);
}

#[test]
fn a_rule_added_later_never_stops_a_kept_document_reading() {
    let edits: [(&str, Edit); 3] = [
        ("/overall_risk/stop_loss/value_paise", |doc| {
            doc["overall_risk"]["stop_loss"]["value_paise"] = json!(600_000);
        }),
        ("/legs/0/risk/stop_loss", |doc| {
            doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 0 });
        }),
        ("/parameters/sl_pct/sweep", |doc| {
            doc["parameters"]["sl_pct"]["sweep"] = json!({ "from": 0, "to": 40, "step": 10 });
        }),
    ];
    for (path, edit) in edits {
        let (validated, read) = both(edit);
        assert!(validated.document.is_none(), "{path}");
        assert!(
            validated.issues.iter().any(|issue| issue.path == path),
            "{path}: {:?}",
            validated.issues
        );
        assert_eq!(read.issues, [], "{path}");
        let document = read.document.unwrap_or_else(|| panic!("{path}"));
        assert_eq!(document.legs.len(), 2, "{path}");
    }
}

#[test]
fn a_document_the_reader_cannot_read_reads_nothing_and_says_where() {
    let (_, read) = both(|doc| doc["legs"] = json!("none"));
    assert_eq!(read.document, None);
    assert!(
        read.issues.iter().any(|issue| issue.path == "/legs"),
        "{:?}",
        read.issues
    );
    let text = read_alone("{\"schema_version\": 1,");
    assert_eq!(text.document, None);
    assert_eq!(
        text.issues[0].message,
        "not JSON: expected a key at byte 21"
    );
}
