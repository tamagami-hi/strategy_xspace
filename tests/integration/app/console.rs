use crate::app::{ADMIN_EMAIL, ADMIN_PASSWORD, ADMIN_USERNAME, Auth, TestApp};
use reqwest::Method;
use serde_json::json;
use std::io::Write;
use std::process::{Command, Stdio};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const NEW_PASSWORD: &str = "a brand new admin password";

struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
}

fn console(app: &TestApp, args: &[&str], input: &str) -> Ran {
    let mut child = Command::new(BINARY)
        .args(args)
        .env_clear()
        .envs(std::env::vars().filter(|(name, _)| !name.starts_with("SSP_")))
        .env("SSP_DATABASE_URL", app.database_url())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    Ran {
        code: output.status.code().unwrap(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

async fn me_code(app: &TestApp, auth: &Auth) -> (u16, Option<String>) {
    let reply = app.call(Method::GET, "/api/v1/auth/me", auth, None).await;
    let code = reply.body["error"]["code"].as_str().map(str::to_string);
    (reply.status, code)
}

async fn login_status(app: &TestApp, password: &str, email: &str) -> u16 {
    let body = json!({"username": ADMIN_USERNAME, "password": password});
    app.call(
        Method::POST,
        "/api/v1/auth/login",
        &Auth::email(email),
        Some(body),
    )
    .await
    .status
}

async fn actions(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("select action from audit_events where action like 'admin_cli%' order by id")
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn reset_password_reads_it_twice_and_revokes_every_admin_session() {
    let app = TestApp::start().await;
    let before = app.admin().await;
    let ran = console(
        &app,
        &["admin", "reset-password"],
        &format!("{NEW_PASSWORD}\n{NEW_PASSWORD}\n"),
    );
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert!(
        ran.stderr.contains("New password for admin: "),
        "{}",
        ran.stderr
    );
    assert!(ran.stderr.contains("Repeat it: "), "{}", ran.stderr);
    assert!(
        ran.stdout
            .contains("the admin's password is reset and its 1 session revoked"),
        "{}",
        ran.stdout
    );
    assert!(!ran.stderr.contains(NEW_PASSWORD) && !ran.stdout.contains(NEW_PASSWORD));
    assert_eq!(
        me_code(&app, &before).await,
        (401, Some("session_expired".to_string()))
    );
    assert_eq!(login_status(&app, ADMIN_PASSWORD, ADMIN_EMAIL).await, 401);
    assert_eq!(login_status(&app, NEW_PASSWORD, ADMIN_EMAIL).await, 200);
    assert_eq!(actions(&app).await, ["admin_cli_reset_password"]);
    app.stop().await;
}

#[tokio::test]
async fn reset_password_refuses_two_different_entries_or_a_weak_one() {
    let app = TestApp::start().await;
    let session = app.admin().await;
    for (input, message) in [
        (
            format!("{NEW_PASSWORD}\nsomething else entirely\n"),
            "the two entries differ",
        ),
        (
            "short\nshort\n".to_string(),
            "a password needs at least 12 characters",
        ),
        (String::new(), "no password was entered"),
    ] {
        let ran = console(&app, &["admin", "reset-password"], &input);
        assert_eq!(ran.code, 1, "{input:?}: {}", ran.stderr);
        assert!(ran.stderr.contains(message), "{}", ran.stderr);
    }
    assert_eq!(me_code(&app, &session).await.0, 200);
    assert_eq!(login_status(&app, ADMIN_PASSWORD, ADMIN_EMAIL).await, 200);
    assert!(actions(&app).await.is_empty());
    app.stop().await;
}

#[tokio::test]
async fn set_email_rebinds_the_admin_and_revokes_its_sessions() {
    let app = TestApp::start().await;
    let before = app.admin().await;
    let ran = console(&app, &["admin", "set-email", "New.Admin@Example.com"], "");
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert!(
        ran.stdout
            .contains("the admin is bound to new.admin@example.com and its 1 session revoked"),
        "{}",
        ran.stdout
    );
    assert_eq!(
        me_code(&app, &before).await,
        (401, Some("session_expired".to_string()))
    );
    assert_eq!(login_status(&app, ADMIN_PASSWORD, ADMIN_EMAIL).await, 401);
    assert_eq!(
        login_status(&app, ADMIN_PASSWORD, "new.admin@example.com").await,
        200
    );
    let detail: Option<String> = sqlx::query_scalar(
        "select detail->>'email' from audit_events where action = 'admin_cli_set_email'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(detail.as_deref(), Some("new.admin@example.com"));
    app.stop().await;
}

#[tokio::test]
async fn set_email_refuses_a_malformed_or_taken_email() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    app.create_user(&admin, "teammate", "teammate@example.com")
        .await;
    for (email, message) in [
        ("not-an-email", "not-an-email is not an email address"),
        (
            "teammate@example.com",
            "teammate@example.com is another account's",
        ),
    ] {
        let ran = console(&app, &["admin", "set-email", email], "");
        assert_eq!(ran.code, 1, "{email}: {}", ran.stderr);
        assert!(ran.stderr.contains(message), "{}", ran.stderr);
    }
    assert_eq!(me_code(&app, &admin).await.0, 200);
    app.stop().await;
}

#[tokio::test]
async fn a_password_given_as_an_argument_is_a_usage_error() {
    let app = TestApp::start().await;
    let ran = console(&app, &["admin", "reset-password", NEW_PASSWORD], "");
    assert_eq!(ran.code, 2);
    assert!(ran.stderr.contains("takes no argument"), "{}", ran.stderr);
    assert!(!ran.stderr.contains(NEW_PASSWORD), "{}", ran.stderr);
    assert_eq!(login_status(&app, ADMIN_PASSWORD, ADMIN_EMAIL).await, 200);
    app.stop().await;
}
