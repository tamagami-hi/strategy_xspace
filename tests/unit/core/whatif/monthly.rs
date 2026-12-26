use super::*;
use crate::whatif::made::weekdays;
use crate::whatif::past::PastMinute;
use crate::whatif::walk::tests::trading;

fn nifty(expiry: Date) -> bool {
    is_monthly(Index::Nifty, expiry).unwrap()
}

#[test]
fn a_monthly_expiry_is_the_last_planned_weekday_of_its_month_moved_back_over_holidays() {
    assert!(nifty(date!(2021 - 07 - 29)) && !nifty(date!(2021 - 07 - 22)));
    assert!(nifty(date!(2021 - 03 - 24)), "Thursday the 25th was shut");
    assert!(!nifty(date!(2022 - 08 - 31)), "planned for 1 September");
    assert!(nifty(date!(2025 - 08 - 28)));
    assert!(nifty(date!(2025 - 09 - 30)) && !nifty(date!(2025 - 09 - 23)));
    assert!(nifty(date!(2026 - 12 - 29)) && !nifty(date!(2026 - 12 - 22)));
    for index in [Index::Banknifty, Index::Finnifty, Index::Sensex] {
        assert_eq!(is_monthly(index, date!(2021 - 07 - 29)), None);
    }
}

fn table(dates: &[Date], expiries: &[Date]) -> PastTable {
    let row = |date: &Date| {
        let expiry = *expiries.iter().find(|expiry| *expiry >= date).unwrap();
        PastMinute {
            date: *date,
            minute: 555,
            expiry,
            days_left: u16::from(expiry != *date),
            spot_paise: None,
            vix_x100: None,
            smile: None,
            gap: None,
        }
    };
    PastTable::of(&dates.iter().map(row).collect::<Vec<_>>())
}

#[test]
fn the_rule_is_held_against_the_expiry_that_the_next_day_carries() {
    let dates = weekdays(date!(2021 - 07 - 01), 26);
    let expiries = [
        date!(2021 - 07 - 01),
        date!(2021 - 07 - 08),
        date!(2021 - 07 - 15),
        date!(2021 - 07 - 22),
        date!(2021 - 07 - 29),
        date!(2021 - 08 - 05),
    ];
    let trading = trading(&dates);
    let asked = |dates: &[Date], expiries: &[Date]| {
        held_against_the_next_expiry(&table(dates, expiries), (Index::Nifty, &trading))
    };
    let of = |expiry_days: usize, monthly: usize, differ: &[&str]| json!({"expiry_days": expiry_days, "monthly": monthly, "differ": differ});
    assert_eq!(asked(&dates, &expiries), of(5, 1, &[]));
    let mut a_day_shut = dates.clone();
    a_day_shut.retain(|date| *date != date!(2021 - 07 - 30));
    assert_eq!(asked(&a_day_shut, &expiries), of(4, 0, &[]));
    let mut one_less = expiries.to_vec();
    one_less.remove(4);
    let differs = of(4, 0, &["2021-07-22"]);
    assert_eq!(asked(&dates, &one_less), differs);
}
