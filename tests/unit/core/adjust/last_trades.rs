use super::*;
use crate::exposure::support::view_day;
use crate::results::fills::ChargeComponents;
use crate::results::support::fill;
use time::macros::date;

const FIRST: Date = date!(2026 - 10 - 29);
const NEXT: Date = date!(2026 - 10 - 30);

fn priced_on(date: Date) -> Fill {
    Fill {
        date,
        opens: false,
        unfilled_at_close: true,
        charges: ChargeComponents {
            stt: Some(0),
            ..ChargeComponents::default()
        },
        ..fill(1)
    }
}

fn day_of(date: Date, net: Option<i64>, kept: bool) -> ViewDay {
    let mut viewed = view_day(date, net);
    viewed.day.net_pnl = net;
    ViewDay { kept, ..viewed }
}

#[test]
fn a_day_counts_once_however_many_of_its_exits_were_priced_so() {
    let days = [
        day_of(FIRST, Some(-12_345_678), true),
        day_of(NEXT, Some(100), true),
    ];
    let fills = [priced_on(FIRST), priced_on(FIRST)];
    let found = last_trades(&fills, &days, |date| date).unwrap();
    let told = LastTradeDay {
        exits: 2,
        net_paise: Some(-12_345_678),
    };
    assert_eq!(found.days, BTreeMap::from([(FIRST, told)]));
    let label = "-₹1,23,456.78 of the net P&L is from 1 day with an exit priced at its contract's last price in the data";
    assert_eq!(found.label(), label);
    let both = last_trades(&[priced_on(FIRST), priced_on(NEXT)], &days, |date| date).unwrap();
    assert!(
        both.label()
            .starts_with("-₹1,23,455.78 of the net P&L is from 2 days with")
    );
}

#[test]
fn a_day_the_view_left_out_and_an_exit_of_an_older_release_count_for_nothing() {
    let days = [
        day_of(FIRST, Some(100), false),
        day_of(NEXT, Some(100), true),
    ];
    let uncharged = Fill {
        charges: ChargeComponents::default(),
        ..priced_on(NEXT)
    };
    assert_eq!(
        last_trades(&[priced_on(FIRST), uncharged], &days, |date| date),
        None
    );
}

#[test]
fn a_day_whose_net_is_unknown_makes_the_part_unknown() {
    let days = [day_of(FIRST, None, true)];
    let found = last_trades(&[priced_on(NEXT)], &days, |_| FIRST).unwrap();
    assert_eq!(found.net_paise(), None);
    assert!(
        found
            .label()
            .starts_with("an unknown part of the net P&L is from 1 day")
    );
}

#[test]
fn paise_read_as_rupees_with_their_groups() {
    let texts = [0, 5, 99_999, 100_000, 1_000_000_000].map(rupees);
    assert_eq!(
        texts,
        ["₹0.00", "₹0.05", "₹999.99", "₹1,000.00", "₹1,00,00,000.00"]
    );
}
