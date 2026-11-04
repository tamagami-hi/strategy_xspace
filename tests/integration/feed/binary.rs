use crate::http::get;
use crate::process::{Service, free_address, run_to_exit};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-feed");

#[test]
fn unconfigured_it_logs_both_lines_serves_health_and_stops_on_sigterm() {
    let addr = free_address();
    let mut feed = Service::start(BINARY, &[("SSP_FEED_BIND", addr.to_string())]);
    let seen = feed.wait_for_line(&format!("serving the market data API on {addr}"));
    assert!(
        seen.iter()
            .any(|line| line.contains("feed configuration incomplete")),
        "{seen:?}"
    );
    let (status, body) = get(addr, "/health");
    assert_eq!(status, 200);
    assert!(body.contains(r#""status":"unconfigured""#), "{body}");
    assert!(feed.terminate().success());
}

#[test]
fn a_malformed_bind_stops_it_with_the_error() {
    let output = run_to_exit(BINARY, &[], &[("SSP_FEED_BIND", "nowhere".to_string())]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("SSP_FEED_BIND is not an address: nowhere"),
        "{stderr}"
    );
}

#[test]
fn a_check_without_its_flags_stops_with_what_it_needs() {
    let output = run_to_exit(BINARY, &["check", "--archive", "/a"], &[]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("check needs --registry"), "{stderr}");
}
