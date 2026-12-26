use super::*;
use crate::whatif::bends::tests::grows_as;
use crate::whatif::bends_read::NO_BENDS;
use crate::whatif::bends_read::tests::grown_by;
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
        wings_still_from: 4.0,
        ..Market::of(TRUE, years())
    })
}

#[test]
fn a_market_whose_smile_bends_is_missed_less_by_the_rule_with_the_usual_smile() {
    let whole = a_bending_market();
    let near = whole.days.iter().filter_map(|day| whole.read(day).ok());
    let near: Vec<Judged> = near.filter(|day| day.day.days_left <= 1).collect();
    let bends = grown_by(&[2021, 2022], grows_as(&near, 1.0));
    let of = |bends: Bends| {
        let setting = Setting {
            bends,
            form: Some(Form {
                shape: Shape::Height,
                kind: Kind::One,
            }),
            ..setting(4)
        };
        let read = |day: &FreeDay| whole.read(day);
        measure(&whole.held.trading, &whole.days, &setting, read)
    };
    let (bent, today) = (of(bends.clone()), of(NO_BENDS.clone()));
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
    assert_eq!(numbers(0, Group::OneLeft).1, None, "2020 has none");
    assert_eq!(
        numbers(1, Group::OneLeft),
        (Group::OneLeft, bends.growth(2021, 1))
    );
    assert_eq!(numbers(2, Group::ExpiryDay).1, bends.growth(2022, 0));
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
    assert!(same(2020), "a year without one keeps today's rule");
}
