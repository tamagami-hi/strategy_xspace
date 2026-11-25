use super::*;

#[test]
fn an_error_answers_its_status_and_the_envelope() {
    let error = ApiError::invalid_credentials();
    assert_eq!(error.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        error.body(),
        json!({"error": {
            "code": "invalid_credentials",
            "message": "the username or the password is wrong"
        }})
    );
}

#[test]
fn a_feed_s_internal_error_is_logged_and_not_said() {
    let error = ApiError::from_feed(FeedError::Internal("/srv/archive: gone".into()));
    assert_eq!(error.status, StatusCode::INTERNAL_SERVER_ERROR);
    let said = error.body().to_string();
    assert!(!said.contains("/srv/archive"), "{said}");
    assert!(error.body()["error"]["request_id"].is_string());
    let refused = ApiError::from_feed(FeedError::NoData("no such day".into()));
    assert_eq!(refused.body()["error"]["message"], "no such day");
}

#[test]
fn access_required_carries_no_detail() {
    assert_eq!(
        ApiError::access_required().body(),
        json!({"error": {"code": "access_required", "message": ""}})
    );
}

#[test]
fn a_validation_error_lists_its_details() {
    let error = ApiError::validation(
        "refused",
        vec![Detail {
            path: "email".into(),
            problem: "not an email address".into(),
        }],
    );
    assert_eq!(error.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        error.body(),
        json!({"error": {
            "code": "validation_failed",
            "message": "refused",
            "details": [{"path": "email", "problem": "not an email address"}]
        }})
    );
}

#[test]
fn only_an_internal_error_carries_a_request_id() {
    let internal = ApiError::internal("boom");
    assert_eq!(internal.status, StatusCode::INTERNAL_SERVER_ERROR);
    let body = internal.body();
    assert_eq!(body["error"]["code"], "internal");
    assert_eq!(body["error"]["message"], "internal error");
    let id = body["error"]["request_id"].as_str().unwrap();
    assert_eq!(uuid::Uuid::try_parse(id).unwrap().get_version_num(), 7);
    assert!(
        ApiError::not_found().body()["error"]
            .get("request_id")
            .is_none()
    );
}

#[test]
fn each_code_has_the_status_the_api_names() {
    let cases = [
        (ApiError::session_expired(), 401, "session_expired"),
        (ApiError::account_disabled(), 401, "account_disabled"),
        (ApiError::csrf(), 403, "csrf"),
        (
            ApiError::password_change_required(),
            403,
            "password_change_required",
        ),
        (ApiError::forbidden(), 403, "forbidden"),
        (ApiError::not_found(), 404, "not_found"),
        (ApiError::conflict("taken"), 409, "conflict"),
        (ApiError::bad_request("no"), 400, "bad_request"),
        (ApiError::unconfigured("no db"), 422, "unconfigured"),
    ];
    for (error, status, code) in cases {
        assert_eq!((error.status.as_u16(), error.code), (status, code));
    }
}
