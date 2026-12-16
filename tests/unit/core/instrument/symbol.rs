use crate::instrument::{KeyError, Symbol};

#[test]
fn a_name_of_sixteen_bytes_is_out_of_range_naming_name() {
    assert_eq!(
        Symbol::new("ABCDEFGHIJKLMNOP"),
        Err(KeyError::OutOfRange { field: "name" })
    );
    assert_eq!(
        Symbol::new("ABCDEFGHIJKLMNÉ"),
        Err(KeyError::OutOfRange { field: "name" })
    );
}

#[test]
fn an_empty_name_a_colon_or_a_nul_is_malformed_naming_name() {
    for name in ["", "M:M", ":", "NIFTY\0", "\0"] {
        assert_eq!(
            Symbol::new(name),
            Err(KeyError::Malformed { field: "name" }),
            "{name:?}"
        );
    }
}

#[test]
fn a_name_of_fifteen_bytes_and_a_multi_byte_name_are_kept_whole() {
    for name in ["ABCDEFGHIJKLMNO", "NIFTYÉ", "M&M", "BAJAJ-AUTO", "A"] {
        let symbol = Symbol::new(name);
        assert_eq!(
            symbol.map(|symbol| symbol.to_string()),
            Ok(name.to_string())
        );
        let symbol = symbol.unwrap();
        assert_eq!(symbol.as_str(), name);
        assert_eq!(symbol.to_string(), name);
        assert_eq!(format!("{symbol:?}"), name);
    }
}
