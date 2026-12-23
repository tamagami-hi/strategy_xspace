use super::*;
use crate::mcp::call::MOST_BYTES;
use std::path::PathBuf;

fn answer(value: Value) -> Value {
    match manual_ask(value).unwrap() {
        Ask::Text(text) => serde_json::from_str(&text).unwrap(),
        Ask::Route { .. } => panic!("a manual is answered here"),
    }
}

#[test]
fn every_section_of_every_manual_fits_under_the_cap() {
    for (name, text) in MANUALS {
        let listed = answer(json!({"manual": name}));
        assert!(listed.to_string().len() <= MOST_BYTES, "{name}");
        let (_, found) = sections(text);
        assert!(!found.is_empty(), "{name}");
        for section in found {
            let read = answer(json!({"manual": name, "section": section.heading}));
            assert_eq!(read["text"], section.text);
            assert!(
                read.to_string().len() <= MOST_BYTES,
                "{name}: {}",
                section.heading
            );
        }
    }
}

#[test]
fn the_sections_and_the_opening_are_the_whole_manual() {
    for (name, text) in MANUALS {
        let (lead, found) = sections(text);
        let joined: String = std::iter::once(lead)
            .chain(found.iter().map(|section| section.text))
            .collect();
        assert_eq!(joined, text, "{name}");
    }
    let (_, found) = sections("# T\n\n## One\n```\n## not a heading\n```\n## Two\nx\n");
    let headings: Vec<&str> = found.iter().map(|section| section.heading).collect();
    assert_eq!(headings, ["One", "Two"]);
}

#[test]
fn a_wrong_name_lists_the_right_ones() {
    let wrong = manual_ask(json!({"manual": "test-stack"})).unwrap_err();
    let message = wrong.body()["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    for (name, _) in MANUALS {
        assert!(message.contains(name), "{message}");
    }
    let wrong = manual_ask(json!({"manual": "sweeps", "section": "Nowhere"})).unwrap_err();
    let message = wrong.body()["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, found) = sections(MANUALS[3].1);
    assert!(message.contains(found[0].heading), "{message}");
}

#[test]
fn the_embedded_text_is_the_file() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/manual");
    for (name, text) in MANUALS {
        let file = std::fs::read_to_string(folder.join(format!("{name}.md"))).unwrap();
        assert_eq!(file, text, "{name}");
    }
}

#[test]
fn a_heading_inside_a_section_is_listed_with_it_and_asked_for_gives_that_section() {
    let listed = answer(json!({"manual": "strategies"}));
    let holds = |section: &&Value| {
        section["parts"]
            .as_array()
            .is_some_and(|parts| parts.contains(&json!("Strike rules")))
    };
    let section = listed["sections"].as_array().unwrap().iter().find(holds);
    let heading = &section.unwrap()["heading"];
    let read = answer(json!({"manual": "strategies", "section": "Strike rules"}));
    assert_eq!(&read["section"], heading);
    assert!(read["text"].as_str().unwrap().contains("### Strike rules"));
}
