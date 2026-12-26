use super::*;
use crate::whatif::behind::tests::{Played, RULE};
use crate::whatif::picture::tests::drawn;

#[test]
fn the_page_of_text_names_the_day_the_marks_and_every_option() {
    let (play, known, behind, picture) = drawn(1);
    let timed = play.world.timed(play.today.day);
    let day = Played {
        made: &play.today,
        timed: &timed,
    };
    let told = Told {
        known: &known,
        behind: &behind,
        dialled: &RULE,
        picture: &picture,
        day: &day,
    };
    let text = told.text();
    let first = text.lines().next().unwrap();
    assert!(
        first.contains("not tested yet") && first.contains("10:15"),
        "{first}"
    );
    let heads: Vec<&str> = text.lines().nth(3).unwrap().split_whitespace().collect();
    assert_eq!(heads, ["10:15", "10:30", "11:15", "15:30"]);
    assert!(text.lines().nth(1).unwrap().starts_with("Not in it yet: "));
    let near = picture.strike.unwrap();
    for name in [format!("{near} call"), format!("{near} put")] {
        assert!(text.contains(&name), "{text}");
    }
    assert!(text.contains("normal, straddle"));
    assert!(!text.contains("NaN"));
    let turned = text.lines().last().unwrap();
    assert!(
        turned.starts_with("By 15:15 a fall of 0.66% or more"),
        "{turned}"
    );
    assert!(turned.contains("of 53 paths"), "{turned}");
}
