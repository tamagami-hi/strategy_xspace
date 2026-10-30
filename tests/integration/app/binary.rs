use crate::http::get;
use crate::process::{Service, free_address, run_to_exit};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");

#[test]
fn unconfigured_it_logs_both_lines_serves_health_and_stops_on_sigterm() {
    let addr = free_address();
    let mut app = Service::start(BINARY, &[("SSP_HTTP_ADDR", addr.to_string())]);
    let seen = app.wait_for_line("serving the dashboard from /app/ui/dist");
    assert!(
        seen.iter()
            .any(|line| line.contains("configuration incomplete")),
        "{seen:?}"
    );
    let (status, body) = get(addr, "/health");
    assert_eq!(status, 200);
    assert!(body.contains(r#""status":"unconfigured""#), "{body}");
    assert!(app.terminate().success());
}

#[test]
fn a_malformed_address_stops_it_with_the_error() {
    let output = run_to_exit(BINARY, &[], &[("SSP_HTTP_ADDR", "nowhere".to_string())]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("SSP_HTTP_ADDR is not an address: nowhere"),
        "{stderr}"
    );
}

#[test]
fn with_access_off_on_loopback_it_logs_the_development_sign_in() {
    let addr = free_address();
    let mut app = Service::start(
        BINARY,
        &[
            ("SSP_HTTP_ADDR", addr.to_string()),
            ("SSP_REQUIRE_ACCESS", "false".to_string()),
            ("SSP_DEV_ACCESS_EMAIL", "Dev@Example.com".to_string()),
        ],
    );
    let seen = app.wait_for_line("serving the dashboard from").to_vec();
    assert!(
        seen.iter()
            .any(|line| line.contains("development sign-in as dev@example.com")),
        "{seen:?}"
    );
    let (status, _) = get(addr, "/api/v1/auth/identity");
    assert_eq!(status, 200);
    assert!(app.terminate().success());
}

#[test]
fn with_access_required_it_logs_the_development_email_as_ignored() {
    let addr = free_address();
    let mut app = Service::start(
        BINARY,
        &[
            ("SSP_HTTP_ADDR", addr.to_string()),
            ("SSP_DEV_ACCESS_EMAIL", "dev@example.com".to_string()),
        ],
    );
    let seen = app.wait_for_line("serving the dashboard from").to_vec();
    assert!(
        seen.iter()
            .any(|line| line
                .contains("SSP_DEV_ACCESS_EMAIL is ignored: Cloudflare Access is required")),
        "{seen:?}"
    );
    assert!(!seen.iter().any(|line| line.contains("development sign-in")));
    let (status, body) = get(addr, "/api/v1/auth/identity");
    assert_eq!(status, 401);
    assert!(body.contains("access_required"), "{body}");
    assert!(app.terminate().success());
}

#[test]
fn access_off_on_another_address_stops_it_with_the_error() {
    let output = run_to_exit(
        BINARY,
        &[],
        &[
            ("SSP_HTTP_ADDR", "0.0.0.0:47459".to_string()),
            ("SSP_REQUIRE_ACCESS", "false".to_string()),
        ],
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr
            .contains("SSP_REQUIRE_ACCESS=false needs a loopback SSP_HTTP_ADDR, not 0.0.0.0:47459"),
        "{stderr}"
    );
}
