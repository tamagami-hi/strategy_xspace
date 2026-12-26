use super::tests::{BLEND, drifting, market, read};
use super::*;
use crate::whatif::bends_read::NO_BENDS;
use crate::whatif::bends_read::tests::given;

#[test]
fn a_year_s_own_number_is_held_even_where_the_time_dial_would_miss_less() {
    let held = market(BLEND, (0.6, 0.0));
    let numbers = drifting();
    let made = |bends: &Bends| {
        let tried = Tried::drifts_with(&numbers, bends);
        made_in_passes((&numbers, bends, 4), &tried, |tried| {
            read(&held, &numbers, tried)
        })
    };
    let bends = given(&[(2021, 1.5), (2022, 0.3)]);
    let (bent, today) = (made(&bends), made(&NO_BENDS.clone()));
    let mut asked = 0;
    for (bent, today) in bent.iter().zip(&today) {
        assert_eq!(bent.year, today.year);
        for (after, group) in places() {
            let (bent_one, today_s) = (bent.at(after, group), today.at(after, group));
            let expected = match (bent.year, group.is_marked()) {
                (2021, true) => bends.growth(2021, 0),
                (2022, true) => bends.growth(2022, 0),
                _ => {
                    assert_eq!(bent_one, today_s, "{}", bent.year);
                    continue;
                }
            };
            let Some(one) = bent_one else {
                assert!(today_s.is_none());
                continue;
            };
            asked += 1;
            assert_eq!(one.alone().bend, expected, "{}", bent.year);
            assert_eq!((one.alone().time, one.time_inside), (0.0, true));
        }
    }
    assert!(asked > 8, "{asked}");
}
