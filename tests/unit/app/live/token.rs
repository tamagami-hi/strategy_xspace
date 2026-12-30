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
fn no_token_yet_and_a_service_out_of_reach_are_asked_again_at_the_pace_all_day() {
    for pace in [EACH_MINUTE, SLOWLY] {
        for refusal in [Refusal::NotYet, Refusal::Unreached] {
            let mut asking = Asking::each(pace);
            for now in [NOW, monday().open, monday().close - pace] {
                assert_eq!(asking.after(refusal, now), Next::At(now + pace));
            }
        }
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
fn a_lost_code_waits_for_the_next_step_and_the_third_within_ten_minutes_for_five_minutes() {
    for lost in [Refusal::CodeSpent, Refusal::Unanswered] {
        let mut asking = Asking::each(EACH_MINUTE);
        let mut now = NOW;
        for _ in 0..2 {
            assert_eq!(asking.after(lost, now), Next::At(next_step(now)), "{lost}");
            now = next_step(now);
        }
        for _ in 0..3 {
            assert_eq!(asking.after(lost, now), Next::At(now + SLOWLY), "{lost}");
            now += SLOWLY;
        }
    }
}

#[test]
fn lost_codes_far_apart_never_slow_the_asking_and_never_end_it() {
    let mut asking = Asking::each(EACH_MINUTE);
    let mut now = NOW;
    for _ in 0..20 {
        assert_eq!(
            asking.after(Refusal::CodeSpent, now),
            Next::At(next_step(now))
        );
        for _ in 0..9 {
            now += EACH_MINUTE;
            assert_eq!(
                asking.after(Refusal::NotYet, now),
                Next::At(now + EACH_MINUTE)
            );
        }
        now += EACH_MINUTE;
    }
}

#[test]
fn whatever_the_service_answers_five_lost_codes_never_fall_within_ten_minutes() {
    for order in 0..1_u32 << 14 {
        let mut asking = Asking::each(EACH_MINUTE);
        let mut now = NOW;
        let mut lost = Vec::new();
        for turn in 0..14 {
            let refusal = match order >> turn & 1 {
                1 => Refusal::CodeSpent,
                _ => Refusal::NotYet,
            };
            if refusal == Refusal::CodeSpent {
                lost.push(now);
            }
            let Next::At(next) = asking.after(refusal, now) else {
                panic!("{order:b} ended the day");
            };
            now = next;
        }
        for five in lost.windows(5) {
            assert!(five[4] - five[0] > Duration::minutes(10), "{order:b}");
        }
    }
}

#[test]
fn a_refusal_that_no_waiting_heals_ends_the_day_and_every_other_is_asked_again_slowly() {
    let named = |error| Refusal::Refused { status: 401, error };
    assert_eq!(
        BEYOND_WAITING,
        ["bad_request", "unauthorized", "not_configured"]
    );
    let ends = BEYOND_WAITING
        .map(named)
        .into_iter()
        .chain([Refusal::AnotherAccount]);
    for refusal in ends {
        let next = Asking::each(EACH_MINUTE).after(refusal, NOW);
        assert_eq!(next, Next::Never, "{refusal}");
    }
    let waits = ["rate_limited", "unknown"].map(named);
    for refusal in waits.into_iter().chain([Refusal::Unreadable]) {
        let next = Asking::each(EACH_MINUTE).after(refusal, NOW);
        assert_eq!(next, Next::At(NOW + SLOWLY), "{refusal}");
    }
}

#[test]
fn a_locked_service_is_left_alone_for_longer_than_its_lock_of_ten_minutes() {
    let locked = Refusal::Refused {
        status: 423,
        error: "locked",
    };
    for pace in [EACH_MINUTE, SLOWLY] {
        let Next::At(next) = Asking::each(pace).after(locked, NOW) else {
            panic!("a lock ended the day");
        };
        assert_eq!(next - NOW, Duration::minutes(11));
    }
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
