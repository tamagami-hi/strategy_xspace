use super::*;

#[test]
fn the_libraries_that_could_print_a_secret_are_held_whatever_is_asked_for() {
    let held = "tungstenite=off,tokio_tungstenite=off,reqwest=info,hyper=info,h2=info,rustls=info";
    let given = [
        (None, "info"),
        (Some("  "), "info"),
        (Some("trace"), "trace"),
        (Some("info,ssp_app=debug"), "info,ssp_app=debug"),
        (Some("info,tungstenite::client=trace"), "info"),
        (Some("warn,hyper_util=trace,reqwest::connect=trace"), "warn"),
    ];
    for (asked, kept) in given {
        assert_eq!(directives(asked), format!("{kept},{held}"));
    }
}
