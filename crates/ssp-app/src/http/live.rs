use crate::auth::session::SignedIn;
use crate::db::users::ADMIN;
use crate::http::AppState;
use crate::live::desk::Reader;
use crate::replay::whatif::installed::Standing;
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};
use ssp_core::archive::layout::Underlying;

const NO_RULE: &str = "no_rule";

fn refused(
    state: &AppState,
    standing: &Standing,
    view: &Value,
    name: &str,
) -> Option<&'static str> {
    let desk = match standing {
        Standing::BeingRead => return None,
        Standing::Absent => return Some(NO_RULE),
        Standing::Installed(desk) => desk,
    };
    if desk.installed.ground.index().name() != name {
        return Some(NO_RULE);
    }
    let board = state.boards.of(Underlying::from_name(name)?)?;
    let is_today = view["date"] == json!(board.date.to_string());
    board.refused().filter(|_| is_today)
}

pub async fn status(State(state): State<AppState>, signed_in: SignedIn) -> Json<Value> {
    let reader = match signed_in.user.role == ADMIN {
        true => Reader::Admin,
        false => Reader::Others,
    };
    let mut view = state.live.view(reader, state.clock.now());
    let standing = state.what_if.standing();
    let underlyings = view["underlyings"].as_array().cloned().unwrap_or_default();
    let filled = underlyings.into_iter().map(|mut day| {
        let name = day["underlying"].as_str().unwrap_or_default();
        day["refused"] = json!(refused(&state, &standing, &view, name));
        day
    });
    view["underlyings"] = filled.collect();
    view["snapshots"] = json!(state.boards.snapshots());
    Json(view)
}
