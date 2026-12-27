use super::*;
use crate::archive::source::opens;
use crate::candles::support::{copied, ohlc};
use crate::exchange::Exchange;
use crate::whatif::days::LeftOut;
use crate::whatif::days::tests::{calendar, closed};
use crate::whatif::openings::tests::{asked, record};
use crate::whatif::openings::{open, openings};
use std::path::PathBuf;
use time::Month;
use time::macros::date;

const SENSEX_CHAIN: &str = "1MIN/CHAIN/BSE/SENSEX/2024/2024-03-28.bin.zst";

trait IsPermit<A> {
    const HELD: () = ();
}

struct Permitted;

impl<T: ?Sized> IsPermit<()> for T {}
impl<T: ?Sized + Permit> IsPermit<Permitted> for T {}

const A_BARE_DAY_IS_NO_PERMIT: () = <Day as IsPermit<_>>::HELD;
const A_BARE_DATE_IS_NO_PERMIT: () = <Date as IsPermit<_>>::HELD;

fn same_day(dates: &[Date]) -> BTreeMap<Date, Date> {
    dates.iter().map(|date| (*date, *date)).collect()
}

#[test]
fn a_locked_day_is_read_through_its_opening_and_the_record_stands_before_its_first_byte() {
    let () = A_BARE_DAY_IS_NO_PERMIT;
    let () = A_BARE_DATE_IS_NO_PERMIT;
    let root = copied(&ohlc());
    let calendar = crate::candles::calendar::index_days(root.path(), "SENSEX").unwrap();
    let trading = TradingDays::held(&calendar, Exchange::Bse, &[]);
    let (_folder, record) = record();
    let opened = open(Question::RuleSensex, asked(), &record).unwrap();
    assert_eq!(openings(&record).unwrap().len(), 1);
    assert!(opens::take(root.path()).is_empty());
    let listed = opened.days(&calendar, &trading, same_day);
    let day = listed.days.first().expect("the fixture's one SENSEX day");
    assert_eq!(day.date(), date!(2024 - 03 - 28));
    let chain = chain_of(root.path(), day).unwrap();
    assert_eq!(chain.header.underlying, "SENSEX");
    let read: Vec<PathBuf> = opens::take(root.path()).into_keys().collect();
    assert_eq!(read, [PathBuf::from(SENSEX_CHAIN)]);
}

#[test]
fn a_question_covers_its_own_locked_days_alone() {
    let june = date!(2024 - 06 - 04);
    let november = date!(2026 - 11 - 02);
    let after = date!(2026 - 12 - 28);
    let free = date!(2025 - 01 - 01);
    let covered = |question: Question| {
        [june, november, after, free]
            .into_iter()
            .filter(|date| question.covers(*date))
            .collect::<Vec<Date>>()
    };
    assert_eq!(covered(Question::Rule2024), [june]);
    assert_eq!(covered(Question::Paths2024), [june]);
    assert_eq!(covered(Question::RuleQuotes), [november]);
    assert_eq!(covered(Question::PathsSinceSep2026), [november]);
    assert_eq!(covered(Question::RuleSensex), [june, november, after, free]);
    for question in Question::ALL {
        assert_eq!(Question::from_name(question.name()), Some(question));
    }
}

#[test]
fn a_day_read_for_study_is_named_and_left_out_of_every_opening_that_covers_it() {
    let december = |day| Date::from_calendar_date(2026, Month::December, day).unwrap();
    let october = [26, 27].map(|day| Date::from_calendar_date(2026, Month::October, day).unwrap());
    let studied = [18, 21, 22, 23, 24].map(december);
    let judged = [
        date!(2026 - 09 - 01),
        date!(2026 - 10 - 28),
        december(17),
        december(29),
    ];
    let named: Vec<Date> = october.into_iter().chain(studied).collect();
    let mut held = [&named[..], &judged[..]].concat();
    held.sort();
    let calendar = calendar(&held);
    let trading = TradingDays::held(&calendar, Exchange::Nse, &closed(&held));
    let listed = |question: Question| {
        let (_folder, record) = record();
        let opened = open(question, asked(), &record).unwrap();
        let mut sought = Vec::new();
        let listing = opened.days(&calendar, &trading, |dates| {
            sought = dates.to_vec();
            same_day(dates)
        });
        let dates: Vec<Date> = listing.days.iter().map(Permit::date).collect();
        assert_eq!(sought, dates);
        (dates, listing.left_out)
    };
    let covering = [
        (Question::RuleQuotes, 24),
        (Question::RuleSensex, 31),
        (Question::PathsSinceSep2026, 24),
    ];
    for (question, last) in covering {
        let covered = |dates: &[Date]| -> Vec<Date> {
            let dates = dates.iter().copied();
            dates.filter(|date| *date <= december(last)).collect()
        };
        let (judged, named) = (covered(&judged), covered(&named));
        let left_out = named.iter().map(|date| (*date, LeftOut::ReadForStudy));
        assert_eq!(listed(question), (judged.clone(), left_out.collect()));
        let asked = held.iter().copied();
        let asked: Vec<Date> = asked.filter(|date| question.judges(*date)).collect();
        assert_eq!(asked, judged, "{question:?}");
        assert!(covered(&held).iter().all(|date| question.covers(*date)));
        assert_eq!(question.studied(&held), named);
        assert_eq!(
            question.studied(&[december(22), december(29)]),
            covered(&studied[2..]),
            "from its files on"
        );
    }
    assert_eq!(listed(Question::Rule2024), (vec![], vec![]));
    assert_eq!(LeftOut::ReadForStudy.name(), "read_for_study");
}
