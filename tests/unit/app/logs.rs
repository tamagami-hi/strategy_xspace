use super::*;

#[test]
fn the_library_that_holds_the_lines_address_is_shut_out_whatever_is_asked_for() {
    let shut = "tungstenite=off,tokio_tungstenite=off";
    let given = [
        (None, "info"),
        (Some("  "), "info"),
        (Some("trace"), "trace"),
        (Some("info,ssp_app=debug"), "info,ssp_app=debug"),
        (Some("info,tungstenite::client=trace"), "info"),
    ];
    for (asked, kept) in given {
        assert_eq!(directives(asked), format!("{kept},{shut}"));
    }
}
