use super::*;
use crate::whatif::bends::NO_BEND;
use crate::whatif::bends_read::NO_BENDS;
use crate::whatif::bends_read::tests::given;
use crate::whatif::days::FreeDay;
use crate::whatif::errors::{Distance, Row};
use crate::whatif::form::{After, Form, Group, Key, Kind, Shape, Way};
use crate::whatif::made::Market;
use crate::whatif::make::tests::years;
use crate::whatif::measure::tests::{TRUE, Whole, setting, whole_of};

fn a_bending_market() -> Whole {
    whole_of(Market {
        bend: 14.0,
        bends: 0.6,
        ..Market::of(TRUE, years())
    })
}

#[test]
fn a_market_whose_smile_bends_is_missed_less_by_the_rule_that_bends_by_its_number() {
    let whole = a_bending_market();
    let bends = given(&[(2021, 0.6), (2022, 0.6)]);
    let of = |bends: Bends| {
        let setting = Setting {
            bends,
            form: Some(Form {
                shape: Shape::Height,
                kind: Kind::One,
            }),
            ..setting(4)
        };
        let read = |day: &FreeDay| whole.read(day).map(Judged::with_a_bend);
        measure(&whole.held.trading, &whole.days, &setting, read)
    };
    let (bent, today) = (of(bends), of(NO_BENDS.clone()));
    let form = bent.kept.choice.as_ref().unwrap().form;
    assert_eq!((form.shape, form.kind), (Shape::Height, Kind::One));
    let numbers = |year: usize, group| {
        let key = Key {
            after: After::Sixty,
            group,
            way: Way::Fall,
        };
        let made = bent.kept.years[year].at(form, key).unwrap();
        (made.from, made.time.alone().bend)
    };
    assert_eq!(numbers(0, Group::OneLeft).1, None, "2020 has no number");
    assert_eq!(numbers(1, Group::OneLeft), (Group::OneLeft, Some(0.6)));
    assert_eq!(numbers(2, Group::ExpiryDay).1, Some(0.6));
    let missed = |found: &Measured, year: i32, distance: Distance| {
        let days = found.kept.errors.iter();
        let days = days.filter(|day| day.date.year() == year);
        let means = days.filter_map(|day| {
            let far = |row: &Row| row.key.after == After::Sixty && row.distance == distance;
            Some(day.means(far)?[SIMPLE + form.at()])
        });
        means.sum::<f64>()
    };
    let against = |distance| missed(&bent, 2021, distance) / missed(&today, 2021, distance);
    let (far, near) = (against(Distance::Far), against(Distance::Near));
    assert!(far < 0.8 && near < 1.02, "{far} {near}");
    let same = |year| missed(&bent, year, Distance::Far) == missed(&today, year, Distance::Far);
    assert!(same(2020), "a year without a number keeps today's rule");
}

#[test]
fn a_start_without_a_bend_is_counted_and_makes_and_judges_nothing() {
    let mut market = Market::of(TRUE, years()[..2].to_vec());
    market.strikes_a_side = 5;
    let whole = whole_of(market);
    let day = whole.read(&whole.days[0]).unwrap();
    let pairs = |day: &Judged| {
        let (mut missed, mut pairs) = (crate::whatif::judge::Missed::new(), 0);
        day.each_pair(900, &mut missed, |_| pairs += 1);
        (pairs, missed.get(&format!("start_{NO_BEND}")).copied())
    };
    let (every, none) = pairs(&day);
    let (read, without) = pairs(&day.with_a_bend());
    assert_eq!(none, None);
    assert!(
        read < every && without.is_some(),
        "{read} {every} {without:?}"
    );
}
