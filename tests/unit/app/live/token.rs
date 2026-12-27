use super::*;
use crate::live::hours::tests::monday;
use crate::live::morning::tests::served::{TokenService, grant, refusal};
use crate::live::settings::tests::made_up;
use time::macros::datetime;

const NOW: OffsetDateTime = datetime!(2026-12-28 08:32:07 +05:30);
const TOKEN: &str = "a-made-up-token";

async fn answered(answer: (u16, String)) -> (Result<Secret, Refusal>, TokenService) {
    let service = TokenService::answering([answer]).await;
    let settings = made_up(&service.url());
    (ask(&client().unwrap(), &settings, NOW).await, service)
}

#[tokio::test]
async fn the_token_is_asked_for_with_the_two_headers_the_account_and_the_code_of_the_step() {
    let (token, service) = answered(grant(TOKEN)).await;
    assert_eq!(token, Ok(Secret(TOKEN.to_string())));
    let asked = service.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].access_id, "made-up-id.access");
    assert_eq!(asked[0].access_secret, "made-up-access-word");
    let code = made_up("https://token.example.test").seed.code_at(NOW);
    assert_eq!(asked[0].body, json!({"client_id": "MU0001", "totp": code}));
}

#[tokio::test]
async fn each_refusal_of_the_service_keeps_its_own_name() {
    let given = [
        (refusal(503, "no_token_yet"), Refusal::NotYet),
        (refusal(409, "code_already_used"), Refusal::CodeSpent),
        (
            refusal(401, "unauthorized"),
            Refusal::Refused {
                status: 401,
                error: "unauthorized",
            },
        ),
        (
            refusal(423, "locked"),
            Refusal::Refused {
                status: 423,
                error: "locked",
            },
        ),
        (
            refusal(503, "locked"),
            Refusal::Refused {
                status: 503,
                error: "locked",
            },
        ),
        (
            refusal(500, "made up here"),
            Refusal::Refused {
                status: 500,
                error: "unknown",
            },
        ),
        (
            (500, "<html>".to_string()),
            Refusal::Refused {
                status: 500,
                error: "unknown",
            },
        ),
    ];
    for (answer, expected) in given {
        assert_eq!(answered(answer).await.0, Err(expected));
    }
}

#[tokio::test]
async fn an_answer_for_another_account_an_odd_one_and_an_endless_one_give_no_token() {
    let other = json!({"broker": "kite", "client_id": "MU0002", "access_token": TOKEN});
    let odd = json!({"broker": "kite", "client_id": "MU0001", "access_token": "  "});
    let endless = "x".repeat(MOST_ANSWER_BYTES + 1);
    let given = [
        (other.to_string(), Refusal::AnotherAccount),
        (odd.to_string(), Refusal::Unreadable),
        ("{}".to_string(), Refusal::Unreadable),
        (endless, Refusal::Unreadable),
    ];
    for (body, expected) in given {
        assert_eq!(answered((200, body)).await.0, Err(expected));
    }
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let elsewhere = TokenService::answering([grant(TOKEN)]).await;
    let (token, _) = answered((307, elsewhere.url())).await;
    let expected = Refusal::Refused {
        status: 307,
        error: "unknown",
    };
    assert_eq!(token, Err(expected));
    assert!(elsewhere.asked().is_empty());
}

#[tokio::test]
async fn a_service_that_is_not_there_is_named_so() {
    let settings = made_up("http://127.0.0.1:9/api/v1/token");
    let token = ask(&client().unwrap(), &settings, NOW).await;
    assert_eq!(token, Err(Refusal::Unreached));
}

#[test]
fn no_token_yet_and_a_service_out_of_reach_are_asked_again_until_the_close() {
    let hours = monday();
    for refusal in [Refusal::NotYet, Refusal::Unreached] {
        let after = |now| Asking::default().after(refusal, now, &hours);
        let minute = Duration::minutes(1);
        assert_eq!(after(NOW), Next::At(NOW + minute));
        assert_eq!(after(hours.open - minute), Next::At(hours.open));
        let late = hours.open - minute + Duration::seconds(1);
        assert_eq!(after(late), Next::At(late + SLOWLY));
        let last = hours.close - SLOWLY - Duration::seconds(1);
        assert_eq!(after(last), Next::At(last + SLOWLY));
        assert_eq!(after(hours.close - SLOWLY), Next::Never);
    }
}

#[tokio::test]
async fn a_service_that_is_down_behind_its_edge_counts_as_not_reached() {
    let page = || "<html>".to_string();
    let down = [502, 504, 520, 522, 530, 503].map(|status| (status, page()));
    for answer in down {
        let status = answer.0;
        assert_eq!(
            answered(answer).await.0,
            Err(Refusal::Unreached),
            "{status}"
        );
    }
    for answer in [
        (500, page()),
        (531, page()),
        (519, page()),
        refusal(503, "locked"),
    ] {
        let refused = answered(answer).await.0.unwrap_err();
        assert!(matches!(refused, Refusal::Refused { .. }), "{refused:?}");
    }
}

#[test]
fn a_spent_code_waits_for_the_next_step_and_the_third_one_ends_it() {
    let mut asking = Asking::default();
    for _ in 0..2 {
        let next = asking.after(Refusal::CodeSpent, NOW, &monday());
        assert_eq!(next, Next::At(next_step(NOW)));
    }
    assert_eq!(
        asking.after(Refusal::CodeSpent, NOW, &monday()),
        Next::Never
    );
}

#[test]
fn every_other_refusal_is_final() {
    let named = |error| Refusal::Refused { status: 401, error };
    let others = [
        named("unauthorized"),
        named("locked"),
        named("rate_limited"),
        named("unknown"),
        Refusal::Unreadable,
        Refusal::AnotherAccount,
    ];
    for refusal in others {
        assert_eq!(
            Asking::default().after(refusal, NOW, &monday()),
            Next::Never,
            "{refusal}"
        );
    }
}

#[test]
fn a_code_that_was_sent_and_not_answered_has_one_more_try_with_the_next_one() {
    let mut asking = Asking::default();
    let next = asking.after(Refusal::Unanswered, NOW, &monday());
    assert_eq!(next, Next::At(next_step(NOW)));
    assert_eq!(
        asking.after(Refusal::Unanswered, NOW, &monday()),
        Next::Never
    );
}

#[tokio::test]
async fn a_service_that_takes_the_code_and_says_nothing_is_told_from_one_never_reached() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/api/v1/token", listener.local_addr().unwrap());
    let takes = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut taken = [0; 64];
        tokio::io::AsyncReadExt::read_exact(&mut stream, &mut taken)
            .await
            .unwrap();
    });
    let token = ask(&client().unwrap(), &made_up(&url), NOW).await;
    assert_eq!(token, Err(Refusal::Unanswered));
    assert_eq!(Refusal::Unanswered.name(), "unreached");
    takes.await.unwrap();
}
