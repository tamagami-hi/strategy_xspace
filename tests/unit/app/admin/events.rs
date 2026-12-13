use super::*;
use serde_json::json;
use time::macros::date;

fn fields(kind: &str) -> EventFields {
    EventFields {
        date: " 2026-10-31 ".into(),
        kind: kind.into(),
        description: " fixture's event & annotation ".into(),
        source: " supplied fixture ".into(),
        underlying: None,
    }
}

#[test]
fn every_schema_kind_has_an_exact_date_and_trimmed_but_preserved_text() {
    for kind in ["budget", "policy", "election", "results", "other"] {
        let result = checked(fields(kind));
        assert!(result.is_ok(), "{result:?}");
        let row = result.unwrap();
        assert_eq!(row.date, date!(2026 - 10 - 31));
        assert_eq!(row.kind, kind);
        assert_eq!(row.description, "fixture's event & annotation");
        assert_eq!(row.source, "supplied fixture");
    }
}

#[test]
fn date_kind_and_both_required_text_fields_are_validated_together() {
    let entry = EventFields {
        date: "2026-02-30".into(),
        kind: "holiday".into(),
        description: " \t ".into(),
        source: "\0".into(),
        underlying: Some("NIFTY 50".into()),
    };
    let result = checked(entry);
    assert!(result.is_err());
    let error = result.unwrap_err();
    assert_eq!(error.code, "validation_failed");
    let paths: Vec<_> = error
        .details
        .iter()
        .map(|item| item["path"].clone())
        .collect();
    assert_eq!(
        paths,
        [
            json!("date"),
            json!("kind"),
            json!("description"),
            json!("source"),
            json!("underlying")
        ]
    );
}

#[test]
fn empty_and_nul_text_and_non_iso_dates_never_reach_postgres() {
    for field in ["description", "source"] {
        for text in ["", " \n ", "left\0right"] {
            let mut entry = fields("other");
            if field == "description" {
                entry.description = text.into();
            } else {
                entry.source = text.into();
            }
            let result = checked(entry);
            assert!(result.is_err(), "{field}: {text:?}");
            let error = result.unwrap_err();
            assert_eq!(error.details.len(), 1);
            assert_eq!(error.details[0]["path"], field);
        }
    }
    for text in ["2026-1-01", "2026-10-31T00:00:00Z", "31/10/2026"] {
        let mut entry = fields("other");
        entry.date = text.into();
        let result = checked(entry);
        assert!(result.is_err(), "{text}");
        let error = result.unwrap_err();
        assert_eq!(error.details.len(), 1);
        assert_eq!(error.details[0]["path"], "date");
    }
}

#[test]
fn an_underlying_is_optional_trimmed_and_named_in_capitals() {
    assert_eq!(checked(fields("budget")).unwrap().underlying, None);
    let mut entry = fields("results");
    entry.underlying = Some(" tcs ".into());
    assert_eq!(checked(entry).unwrap().underlying.as_deref(), Some("TCS"));
    let mut entry = fields("results");
    entry.underlying = Some("M&M".into());
    assert_eq!(checked(entry).unwrap().underlying.as_deref(), Some("M&M"));
    for bad in ["", "  ", "NIFTY 50", "OPT:NFO", "A\0B"] {
        let mut entry = fields("results");
        entry.underlying = Some(bad.into());
        let error = checked(entry).unwrap_err();
        assert_eq!(error.details.len(), 1, "{bad:?}");
        assert_eq!(error.details[0]["path"], "underlying", "{bad:?}");
    }
}
