use super::*;
use time::macros::datetime;

const NOW: OffsetDateTime = datetime!(2026-12-28 10:00 +05:30);

#[test]
fn the_pauses_grow_to_a_minute_and_start_again_after_a_line_that_stood() {
    let mut reopening = Reopening::default();
    let mut now = NOW;
    let mut pauses = Vec::new();
    for _ in 0..8 {
        reopening.opens(now);
        let again = reopening.after_a_loss(now);
        pauses.push((again - now).whole_seconds());
        now = again;
    }
    assert_eq!(pauses, [1, 2, 4, 8, 16, 32, 60, 60]);
    reopening.opens(now);
    let later = now + Duration::minutes(1);
    assert_eq!(reopening.after_a_loss(later), later + Duration::seconds(1));
}

#[test]
fn it_is_opened_ten_times_an_hour_at_most() {
    let mut reopening = Reopening::default();
    let mut now = NOW;
    let mut opened = Vec::new();
    for _ in 0..25 {
        reopening.opens(now);
        opened.push(now);
        now = reopening.after_a_loss(now + Duration::seconds(3));
    }
    for (first, eleventh) in opened.iter().zip(&opened[10..]) {
        assert!(
            *eleventh - *first >= Duration::hours(1),
            "{first} {eleventh}"
        );
    }
    assert!(opened[9] - opened[0] < Duration::minutes(10));
}
