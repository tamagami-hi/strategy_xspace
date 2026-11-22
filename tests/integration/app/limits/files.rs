use super::*;
use crate::app::ACCESS_EMAIL;
use tempfile::TempDir;
use tokio::task::JoinSet;

const DASHBOARD: [(&str, &str); 6] = [
    ("index.html", "<!doctype html><title>StrategySpace</title>"),
    ("assets/index-CwtzNgAn.js", "export const app = 1;"),
    ("assets/index-DOJmWIui.css", ":root { color: black; }"),
    (
        "assets/plotly-cartesian.min-Dd6EjeNS.js",
        "export const plotly = 1;",
    ),
    ("assets/geist-latin-wght-normal-BgDaEnEv.woff2", "wOF2"),
    ("favicon.svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
];

const PATHS: [&str; 8] = [
    "/",
    "/index.html",
    "/assets/index-CwtzNgAn.js",
    "/assets/index-DOJmWIui.css",
    "/assets/plotly-cartesian.min-Dd6EjeNS.js",
    "/assets/geist-latin-wght-normal-BgDaEnEv.woff2",
    "/favicon.svg",
    "/strategies/new",
];

fn dashboard_home() -> TempDir {
    let home = tempfile::tempdir().unwrap();
    let dist = home.path().join("ui").join("dist");
    for (path, text) in DASHBOARD {
        let file = dist.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    home
}

async fn burst(app: &TestApp, auth: &Auth, count: usize) -> Vec<(String, u16)> {
    let mut tasks = JoinSet::new();
    for index in 0..count {
        let path = PATHS[index % PATHS.len()];
        let request = reqwest::Client::new()
            .get(app.url(path))
            .header("cf-access-jwt-assertion", app.token(ACCESS_EMAIL))
            .header(
                "cookie",
                format!("ssp_session={}", auth.cookie.as_ref().unwrap()),
            );
        tasks.spawn(async move {
            let status = request.send().await.unwrap().status().as_u16();
            (path.to_string(), status)
        });
    }
    tasks.join_all().await
}

fn all_answered(replies: &[(String, u16)]) {
    let refused: Vec<_> = replies
        .iter()
        .filter(|(_, status)| *status != 200)
        .collect();
    assert_eq!(replies.len(), 60);
    assert!(refused.is_empty(), "refused: {refused:?}");
}

#[tokio::test]
async fn a_burst_of_sixty_dashboard_files_all_answer_and_spend_nothing_of_the_session() {
    let home = dashboard_home();
    let app = TestApp::start_with(&[("SSP_HOME", Some(home.path().to_str().unwrap()))]).await;
    let auth = app.admin().await;
    all_answered(&burst(&app, &auth, 60).await);
    exhaust(&app, &auth).await;
    all_answered(&burst(&app, &auth, 60).await);
    limited(&request(&app, &auth).await);
    let reply = app.call(Method::GET, "/api/v1/absent", &auth, None).await;
    limited(&reply);
    app.stop().await;
}
