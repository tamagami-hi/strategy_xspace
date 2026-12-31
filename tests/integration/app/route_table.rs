pub const RUN: &str = "01a18e00-0000-7000-8000-000000000000";
pub const USER: &str = "01a18e00-0000-7000-8000-000000000001";
pub const STRATEGY: &str = "01a18e00-0000-7000-8000-000000000002";

pub const ROUTES: &[(&str, &str)] = &[
    ("GET", "/api/v1/auth/identity"),
    ("POST", "/api/v1/auth/login"),
    ("POST", "/api/v1/auth/logout"),
    ("GET", "/api/v1/auth/me"),
    ("GET", "/api/v1/live/status"),
    ("GET", "/api/v1/live/chain"),
    ("POST", "/api/v1/auth/change-password"),
    ("GET", "/api/v1/admin/users"),
    ("POST", "/api/v1/admin/users"),
    ("PATCH", "/api/v1/admin/users/{id}"),
    ("POST", "/api/v1/admin/users/{id}/reset-password"),
    ("GET", "/api/v1/admin/usage"),
    ("GET", "/api/v1/admin/jobs"),
    ("POST", "/api/v1/admin/jobs/{id}/cancel"),
    ("GET", "/api/v1/admin/audit"),
    ("GET", "/api/v1/admin/mcp-clients"),
    ("POST", "/api/v1/admin/mcp-clients"),
    ("POST", "/api/v1/admin/mcp-clients/{id}/revoke"),
    ("GET", "/api/v1/admin/market-events"),
    ("POST", "/api/v1/admin/market-events"),
    ("DELETE", "/api/v1/admin/market-events/{id}"),
    ("GET", "/api/v1/admin/market-event-spans"),
    ("POST", "/api/v1/admin/market-event-spans"),
    ("DELETE", "/api/v1/admin/market-event-spans/{id}"),
    ("GET", "/api/v1/admin/market"),
    ("POST", "/api/v1/admin/market/market-scan"),
    ("POST", "/api/v1/admin/market/lot-refresh"),
    ("GET", "/api/v1/admin/lot-days"),
    ("GET", "/api/v1/admin/lot-days/downloads"),
    ("GET", "/api/v1/admin/lot-days/{date}"),
    ("GET", "/api/v1/admin/storage"),
    ("PUT", "/api/v1/admin/storage/budget"),
    ("POST", "/api/v1/admin/store/transcode"),
    ("POST", "/api/v1/admin/store/evict"),
    ("GET", "/api/v1/admin/settings"),
    ("PUT", "/api/v1/admin/settings/{key}"),
    ("GET", "/api/v1/admin/risk-free-rates"),
    ("POST", "/api/v1/admin/risk-free-rates"),
    ("PATCH", "/api/v1/admin/risk-free-rates/{id}"),
    ("POST", "/api/v1/admin/risk-free-rates/{id}/verify"),
    ("GET", "/api/v1/admin/rates/import"),
    ("POST", "/api/v1/admin/rates/import"),
    ("GET", "/api/v1/admin/holidays"),
    ("POST", "/api/v1/admin/holidays"),
    ("DELETE", "/api/v1/admin/holidays/{id}"),
    ("GET", "/api/v1/admin/weekend-sessions"),
    ("POST", "/api/v1/admin/weekend-sessions"),
    ("DELETE", "/api/v1/admin/weekend-sessions/{id}"),
    ("GET", "/api/v1/admin/special-sessions"),
    ("POST", "/api/v1/admin/special-sessions"),
    ("DELETE", "/api/v1/admin/special-sessions/{id}"),
    ("GET", "/api/v1/admin/lot-rises"),
    ("POST", "/api/v1/admin/lot-rises/put-away"),
    ("GET", "/api/v1/admin/stock-splits"),
    ("POST", "/api/v1/admin/stock-splits"),
    ("PATCH", "/api/v1/admin/stock-splits/{id}"),
    ("DELETE", "/api/v1/admin/stock-splits/{id}"),
    ("POST", "/api/v1/admin/stock-splits/{id}/confirm"),
    ("GET", "/api/v1/admin/brokerage-plans"),
    ("POST", "/api/v1/admin/brokerage-plans"),
    ("PATCH", "/api/v1/admin/brokerage-plans/{id}"),
    ("POST", "/api/v1/admin/brokerage-plans/{id}/verify"),
    ("GET", "/api/v1/admin/freeze-quantities"),
    ("POST", "/api/v1/admin/freeze-quantities"),
    ("PATCH", "/api/v1/admin/freeze-quantities/{id}"),
    ("POST", "/api/v1/admin/freeze-quantities/{id}/verify"),
    ("GET", "/api/v1/admin/lot-sizes"),
    ("POST", "/api/v1/admin/lot-sizes"),
    ("POST", "/api/v1/admin/lot-sizes/import"),
    ("PATCH", "/api/v1/admin/lot-sizes/{id}"),
    ("POST", "/api/v1/admin/lot-sizes/{id}/verify"),
    ("GET", "/api/v1/admin/charges"),
    ("POST", "/api/v1/admin/charges"),
    ("POST", "/api/v1/admin/charges/looked-at"),
    ("PATCH", "/api/v1/admin/charges/{id}"),
    ("POST", "/api/v1/admin/charges/{id}/verify"),
    ("GET", "/api/v1/admin/sessions"),
    ("POST", "/api/v1/admin/sessions"),
    ("PATCH", "/api/v1/admin/sessions/{id}"),
    ("POST", "/api/v1/admin/sessions/{id}/verify"),
    ("GET", "/api/v1/strategies"),
    ("POST", "/api/v1/strategies"),
    ("POST", "/api/v1/strategies/validate"),
    ("GET", "/api/v1/strategies/schema"),
    ("GET", "/api/v1/strategies/{id}"),
    ("PATCH", "/api/v1/strategies/{id}"),
    ("DELETE", "/api/v1/strategies/{id}"),
    ("POST", "/api/v1/strategies/{id}/copy"),
    ("POST", "/api/v1/strategies/{id}/versions"),
    ("GET", "/api/v1/strategies/{id}/versions/{version}"),
    ("GET", "/api/v1/runs"),
    ("POST", "/api/v1/runs"),
    ("GET", "/api/v1/runs/{id}"),
    ("DELETE", "/api/v1/runs/{id}"),
    ("POST", "/api/v1/runs/{id}/cancel"),
    ("GET", "/api/v1/runs/{id}/metrics"),
    ("GET", "/api/v1/runs/{id}/daily"),
    ("GET", "/api/v1/runs/{id}/trades"),
    ("GET", "/api/v1/runs/{id}/positions"),
    ("GET", "/api/v1/runs/{id}/fills"),
    ("GET", "/api/v1/runs/{id}/equity"),
    ("GET", "/api/v1/runs/{id}/events"),
    ("GET", "/api/v1/runs/{id}/breakdown"),
    ("GET", "/api/v1/runs/{id}/slippage"),
    ("POST", "/api/v1/runs/compare"),
    ("POST", "/api/v1/runs/pair"),
    ("GET", "/api/v1/brokerage-plans"),
    ("POST", "/api/v1/strategies/{id}/holdout"),
    ("GET", "/api/v1/strategies/{id}/holdout"),
    ("POST", "/api/v1/holdouts/{id}/spend"),
    ("POST", "/api/v1/sweeps"),
    ("GET", "/api/v1/sweeps"),
    ("GET", "/api/v1/sweeps/{id}"),
    ("DELETE", "/api/v1/sweeps/{id}"),
    ("POST", "/api/v1/sweeps/walk-forward"),
    ("POST", "/api/v1/sweeps/{id}/cancel"),
    ("GET", "/api/v1/sweeps/{id}/trials"),
    ("GET", "/api/v1/sweeps/{id}/surface"),
    ("POST", "/api/v1/analyses"),
    ("GET", "/api/v1/analyses"),
    ("GET", "/api/v1/analyses/{id}"),
    ("DELETE", "/api/v1/analyses/{id}"),
    ("GET", "/api/v1/analyses/{id}/report"),
    ("GET", "/api/v1/analyses/{id}/figures/{name}"),
    ("GET", "/api/v1/analyses/{id}/tables/{name}"),
    ("GET", "/api/v1/runs/{id}/adjustments"),
    ("POST", "/api/v1/runs/{id}/adjustments"),
    ("GET", "/api/v1/runs/{id}/shares"),
    ("POST", "/api/v1/runs/{id}/shares"),
    ("DELETE", "/api/v1/runs/{id}/shares/{user_id}"),
    ("GET", "/api/v1/shared"),
    ("GET", "/api/v1/shares/given"),
    ("GET", "/api/v1/users/directory"),
    ("GET", "/api/v1/notifications"),
    ("POST", "/api/v1/notifications/{id}/read"),
    ("POST", "/api/v1/notifications/read_all"),
    ("GET", "/api/v1/admin/shares"),
    ("DELETE", "/api/v1/admin/shares/{id}/{user_id}"),
    ("POST", "/api/v1/replays"),
    ("GET", "/api/v1/replays/{id}"),
    ("DELETE", "/api/v1/replays/{id}"),
    ("POST", "/api/v1/replays/{id}/control"),
    ("GET", "/api/v1/replays/{id}/stream"),
    ("GET", "/api/v1/replays/{id}/chain"),
    ("GET", "/api/v1/replays/{id}/series"),
    ("GET", "/api/v1/replays/{id}/margin"),
    ("POST", "/api/v1/replays/{id}/orders"),
    ("DELETE", "/api/v1/replays/{id}/legs/{leg}"),
    ("PUT", "/api/v1/replays/{id}/legs/{leg}/risk"),
    ("DELETE", "/api/v1/replays/{id}/legs/{leg}/risk"),
    ("GET", "/api/v1/replays/{id}/book"),
    ("POST", "/api/v1/replays/{id}/book"),
    ("PUT", "/api/v1/replays/{id}/book/charges"),
    ("GET", "/api/v1/replays/{id}/payoff"),
    ("GET", "/api/v1/what-if/offer"),
    ("PUT", "/api/v1/replays/{id}/what-if"),
    ("DELETE", "/api/v1/replays/{id}/what-if"),
    ("GET", "/api/v1/replays/{id}/what-if/picture"),
    ("PUT", "/api/v1/replays/{id}/what-if/kept"),
    ("GET", "/api/v1/replays/{id}/what-if/chain"),
    ("GET", "/api/v1/replays/{id}/what-if/real"),
    ("GET", "/api/v1/replays/{id}/what-if/share"),
    ("GET", "/api/v1/replays/{id}/what-if/table"),
    ("GET", "/api/v1/replays/{id}/what-if/reading"),
    ("GET", "/api/v1/replays/{id}/alerts"),
    ("POST", "/api/v1/replays/{id}/alerts"),
    ("PUT", "/api/v1/replays/{id}/alerts/{alert}"),
    ("DELETE", "/api/v1/replays/{id}/alerts/{alert}"),
    (
        "GET",
        "/api/v1/strategies/{id}/versions/{version}/stand-ins",
    ),
    ("GET", "/api/v1/market/status"),
    ("GET", "/api/v1/market/underlyings"),
    ("GET", "/api/v1/market/days"),
    ("GET", "/api/v1/market/candle-days"),
    ("GET", "/api/v1/market/chain"),
    ("GET", "/api/v1/market/series"),
    ("GET", "/api/v1/market/bars"),
    ("GET", "/api/v1/market/instruments"),
    ("GET", "/api/v1/jobs"),
    ("GET", "/api/v1/jobs/stream"),
];

pub const QUERIED: &[(&str, &str)] = &[("DELETE", "/api/v1/strategies/{id}?results=true")];

pub fn every_route() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    ROUTES.iter().chain(QUERIED)
}

pub fn filled(template: &str) -> String {
    let by_run = [
        "/api/v1/runs",
        "/api/v1/replays",
        "/api/v1/analyses",
        "/api/v1/sweeps",
        "/api/v1/holdouts",
    ];
    let id = if by_run.iter().any(|prefix| template.starts_with(prefix)) {
        RUN
    } else if template.starts_with("/api/v1/strategies") {
        STRATEGY
    } else if template.starts_with("/api/v1/admin/users")
        || template.starts_with("/api/v1/admin/jobs")
        || template.starts_with("/api/v1/admin/mcp-clients")
    {
        USER
    } else {
        "1"
    };
    template
        .replace("{id}", id)
        .replace("{user_id}", USER)
        .replace("{version}", "1")
        .replace("{key}", "max_queued_jobs_per_user")
        .replace("{name}", "permutation")
        .replace("{date}", "2026-12-01")
        .replace("{alert}", "1")
        .replace("{leg}", "1")
}

pub fn routes() -> Vec<(&'static str, String)> {
    let filled_row = |(verb, template): &(&'static str, &str)| (*verb, filled(template));
    every_route().map(filled_row).collect()
}

fn served_paths() -> Vec<String> {
    let source = include_str!("../../../crates/ssp-app/src/http/routes.rs");
    let mut paths: Vec<String> = source
        .split('"')
        .filter(|text| text.starts_with("/api/v1/"))
        .map(str::to_string)
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

#[test]
fn the_table_holds_every_path_the_router_serves() {
    let mut listed: Vec<String> = ROUTES.iter().map(|(_, path)| path.to_string()).collect();
    listed.sort();
    listed.dedup();
    assert_eq!(listed, served_paths());
}
