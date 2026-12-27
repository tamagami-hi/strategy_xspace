use super::*;

async fn an_index_that_is_on(is_on_first: bool) -> Made {
    let made = Made::at(after(10), granted()).await;
    made.begins();
    made.until("open", |made| made.ticker.asked().len() == 2)
        .await;
    made.live.stand(Standing {
        state: State::Live,
        ..Standing::UNKNOWN
    });
    if !is_on_first {
        made.hears(after(10)).await;
    }
    let nifty = Underlying::from_name("NIFTY").unwrap();
    made.live.turn_on(nifty).unwrap();
    made.is_seen().await;
    made.hears(after(10)).await;
    made.until("the options asked for", |made| {
        made.ticker.asked().len() == 4
    })
    .await;
    made
}

#[tokio::test]
async fn an_index_packet_proves_the_line_only_until_options_are_asked_for() {
    let made = an_index_that_is_on(false).await;
    assert_eq!(made.live.line(), Line::Delivers { last: after(10) });
    let made = an_index_that_is_on(true).await;
    let never = Line::Waiting {
        what: For::Line,
        expected: Some(monday().line_from()),
        reason: None,
    };
    assert_eq!(made.live.line(), never);
}

#[tokio::test]
async fn options_that_say_nothing_for_half_a_minute_are_a_line_lost() {
    let made = an_index_that_is_on(false).await;
    for second in 11..=40 {
        made.hears(after(second)).await;
    }
    let late = Line::Waiting {
        what: For::Line,
        expected: None,
        reason: Some("line_late"),
    };
    assert_eq!(made.live.line(), late);
    assert_eq!(made.ticker.heads().len(), 1);
    made.clock.set(after(41));
    let lost = Line::Waiting {
        what: For::Line,
        expected: Some(after(49)),
        reason: Some("line_lost"),
    };
    made.says(lost).await;
}

#[tokio::test]
async fn a_line_that_is_cut_or_falls_silent_is_opened_again_after_its_pause() {
    let made = Made::at(after(10), granted()).await;
    made.begins();
    made.until("open", |made| made.ticker.asked().len() == 2)
        .await;
    made.hears(after(10)).await;
    assert_eq!(made.live.line(), Line::Delivers { last: after(10) });
    made.ticker.drop_the_lines();
    let lost = |at| Line::Waiting {
        what: For::Line,
        expected: Some(at),
        reason: Some("line_lost"),
    };
    made.says(lost(after(18))).await;
    made.at_the_time(after(17)).await;
    assert_eq!(made.ticker.heads().len(), 1);
    made.clock.set(after(18));
    made.until("open again", |made| made.ticker.asked().len() == 4)
        .await;
    made.at_the_time(after(23)).await;
    assert_eq!(made.live.line(), lost(after(18)));
    made.ticker.tell(Message::binary(vec![0])).await;
    made.at_the_time(after(28)).await;
    assert_eq!(made.live.line(), lost(after(18)));
    made.clock.set(after(29));
    made.says(lost(after(45))).await;
    assert_eq!(made.ticker.heads().len(), 2);
}

#[tokio::test]
async fn before_the_open_silence_is_no_loss_and_at_the_close_the_line_ends() {
    let made = Made::at(monday().line_from(), granted()).await;
    made.begins();
    made.until("open", |made| made.ticker.asked().len() == 2)
        .await;
    made.at_the_time(after(-1)).await;
    made.hears(after(-1)).await;
    assert_eq!(made.live.line(), Line::Delivers { last: after(-1) });
    made.clock.set(monday().close);
    made.until("over", Made::is_over).await;
    assert_eq!(made.ticker.heads().len(), 1);
}

#[tokio::test]
async fn index_packets_that_are_always_old_are_a_late_line_and_no_lost_one() {
    let made = Made::at(after(10), granted()).await;
    made.begins();
    made.until("open", |made| made.ticker.asked().len() == 2)
        .await;
    let waits = |expected, reason| Line::Waiting {
        what: For::Line,
        expected,
        reason,
    };
    for second in 11..=60 {
        made.clock.set(after(second));
        made.ticker.tell(price(after(second - 11))).await;
        let expected = match second <= 20 {
            true => waits(Some(monday().line_from()), None),
            false => waits(None, Some("line_late")),
        };
        assert_eq!(made.live.line(), expected, "at {second}");
    }
    assert_eq!(made.ticker.heads().len(), 1);
    made.hears(after(60)).await;
    assert_eq!(made.live.line(), Line::Delivers { last: after(60) });
}
