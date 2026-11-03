use super::*;

#[test]
fn sim6_intrinsic_exercise_is_exact_for_each_quantity_and_rate_date_without_a_selector() {
    for (date, rate, row) in [
        (date!(2026 - 03 - 31), 1_250_000, 6),
        (date!(2026 - 04 - 01), 1_500_000, 7),
    ] {
        for quantity in [1, 65, 200] {
            for cash in [17, 20_003] {
                let settlement = Settlement {
                    cash_paise: cash,
                    quantity,
                    ..exercised(Side::Buy, date)
                };
                let charged = charge_settlement(&tables(true), &settlement);
                let exact_nano = i128::from(cash) * i128::from(quantity) * rate;
                assert_eq!(charged.components.stt_on_exercise, Some(exact_nano));
                assert_eq!(charged.exact_e27, Some(exact_nano * NANO * NANO));
                assert_eq!(charged.components.total(), Some(exact_nano));
                assert_eq!(charged.components.stt, Some(0));
                assert_eq!(charged.components.brokerage, Some(0));
                assert_eq!(charged.components.exchange_txn, Some(0));
                assert_eq!(charged.components.gst, Some(0));
                assert_eq!(charged.rows, [row]);
                assert_eq!(charged.brokerage_row, None);
                assert!(charged.unknown.is_empty());
                assert!(charged.unverified);
                let mut day = DayCharges::default();
                day.add(Exchange::Nse, OPTION, &charged);
                assert_eq!(
                    day.total_paise(),
                    Some(((exact_nano + NANO - 1) / NANO) as i64)
                );
            }
        }
    }
}

#[test]
fn sim6_exercise_overflow_is_unknown_without_the_obsolete_basis_reason() {
    let settlement = Settlement {
        cash_paise: i64::MAX,
        quantity: i64::MAX,
        ..exercised(Side::Buy, date!(2026 - 04 - 01))
    };
    let charged = charge_settlement(&tables(false), &settlement);
    assert_eq!(charged.components.stt_on_exercise, None);
    assert_eq!(charged.exact_e27, None);
    assert_eq!(charged.unknown, ["stt_on_exercise"]);
    let mut day = DayCharges::default();
    day.add(Exchange::Nse, OPTION, &charged);
    assert_eq!(day.total_paise(), None);
}
