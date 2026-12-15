use super::*;
use time::macros::{date, time};

fn session(exchange: Exchange, segment: Segment, close: Time, from: Date) -> SessionRow {
    SessionRow {
        id: 0,
        exchange,
        segment,
        open: time!(09:15),
        close,
        expiring_index_close: None,
        effective_from: from,
        verified: false,
        on_date: None,
    }
}

fn charge(
    exchange: Exchange,
    kind: InstrumentKind,
    component: ChargeComponent,
    side: ChargeSide,
    rate_ppb: i64,
    from: Date,
) -> ChargeRow {
    ChargeRow {
        id: rate_ppb,
        exchange,
        instrument_kind: kind,
        component,
        side,
        basis: ChargeBasis::PremiumTurnover,
        rate_ppb,
        applies_to: None,
        effective_from: from,
        verified: false,
    }
}

fn lot(underlying: &str, size: i32, first_expiry: Date) -> LotSizeRow {
    LotSizeRow {
        id: i64::from(size),
        underlying: underlying.to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        lot_size: size,
        first_expiry,
        verified: false,
    }
}

#[test]
fn the_session_in_force_is_the_latest_row_on_or_before_the_date() {
    use Exchange::{Bse, Nse};
    use Segment::{Cm, Fo};
    let mut december = session(Bse, Fo, time!(15:45), date!(2026 - 12 - 07));
    december.expiring_index_close = Some(time!(15:30));
    let rows = [
        session(Nse, Fo, time!(15:30), date!(2024 - 10 - 01)),
        session(Nse, Fo, time!(15:40), date!(2026 - 08 - 03)),
        december,
        session(Nse, Cm, time!(15:15), date!(2026 - 08 - 03)),
    ];
    let close = |exchange, segment, date| {
        session_in_force(&rows, exchange, segment, date).map(|row| row.close)
    };
    assert_eq!(close(Nse, Fo, date!(2026 - 08 - 02)), Some(time!(15:30)));
    assert_eq!(close(Nse, Fo, date!(2026 - 08 - 03)), Some(time!(15:40)));
    assert_eq!(close(Nse, Fo, date!(2026 - 12 - 07)), Some(time!(15:40)));
    assert_eq!(close(Bse, Fo, date!(2026 - 12 - 07)), Some(time!(15:45)));
    assert_eq!(close(Bse, Fo, date!(2026 - 12 - 06)), None);
    assert_eq!(close(Nse, Cm, date!(2026 - 08 - 03)), Some(time!(15:15)));
    assert_eq!(close(Bse, Cm, date!(2026 - 08 - 03)), None);
    assert_eq!(close(Nse, Fo, date!(2024 - 09 - 30)), None);
    let expiring = session_in_force(&rows, Bse, Fo, date!(2027 - 01 - 04));
    assert_eq!(
        expiring.and_then(|row| row.expiring_index_close),
        Some(time!(15:30))
    );
}

#[test]
fn a_holiday_is_found_for_its_own_exchange_and_date_only() {
    let rows = [HolidayRow {
        date: date!(2026 - 11 - 10),
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    }];
    assert_eq!(
        holiday_on(&rows, Exchange::Nse, date!(2026 - 11 - 10)),
        Some(&rows[0])
    );
    assert_eq!(
        holiday_on(&rows, Exchange::Bse, date!(2026 - 11 - 10)),
        None
    );
    assert_eq!(
        holiday_on(&rows, Exchange::Nse, date!(2026 - 11 - 11)),
        None
    );
}

#[test]
fn a_rate_is_in_force_from_its_date_and_none_before_the_first_row() {
    let rows = [
        RiskFreeRateRow {
            id: 1,
            effective_from: date!(2026 - 06 - 06),
            rate_ppb: 55_000_000,
        },
        RiskFreeRateRow {
            id: 2,
            effective_from: date!(2026 - 10 - 01),
            rate_ppb: 52_500_000,
        },
    ];
    let rate = |date| rate_in_force(&rows, date).map(|row| (row.id, row.rate_ppb));
    assert_eq!(rate(date!(2026 - 06 - 05)), None);
    assert_eq!(rate(date!(2026 - 06 - 06)), Some((1, 55_000_000)));
    assert_eq!(rate(date!(2026 - 09 - 30)), Some((1, 55_000_000)));
    assert_eq!(rate(date!(2026 - 10 - 29)), Some((2, 52_500_000)));
    assert_eq!(rate_in_force(&[], date!(2026 - 10 - 29)), None);
}

#[test]
fn a_charge_is_found_by_the_fill_s_date_for_its_exchange_kind_component_and_side() {
    use ChargeComponent::{ExchangeTxn, Stt};
    use ChargeSide::{Buy, Sell};
    use Exchange::{Bse, Nse};
    use InstrumentKind::{IndexFuture, IndexOption};
    let rows = [
        charge(
            Nse,
            IndexOption,
            Stt,
            Sell,
            1_000_000,
            date!(2024 - 10 - 01),
        ),
        charge(
            Nse,
            IndexOption,
            Stt,
            Sell,
            1_500_000,
            date!(2026 - 04 - 01),
        ),
        charge(
            Bse,
            IndexOption,
            Stt,
            Sell,
            1_500_000,
            date!(2026 - 04 - 01),
        ),
        charge(
            Nse,
            IndexOption,
            ExchangeTxn,
            Buy,
            355_299,
            date!(2026 - 03 - 01),
        ),
        charge(
            Bse,
            IndexOption,
            ExchangeTxn,
            Buy,
            325_000,
            date!(2024 - 10 - 01),
        ),
        charge(Nse, IndexFuture, Stt, Sell, 500_000, date!(2026 - 04 - 01)),
    ];
    let rate = |exchange, kind, component, side, date| {
        charge_in_force(&rows, exchange, kind, component, side, date).map(|row| row.rate_ppb)
    };
    assert_eq!(
        rate(Nse, IndexOption, Stt, Sell, date!(2026 - 03 - 15)),
        Some(1_000_000)
    );
    assert_eq!(
        rate(Nse, IndexOption, Stt, Sell, date!(2026 - 04 - 01)),
        Some(1_500_000)
    );
    assert_eq!(
        rate(Bse, IndexOption, Stt, Sell, date!(2026 - 03 - 15)),
        None
    );
    assert_eq!(
        rate(Nse, IndexOption, Stt, Buy, date!(2026 - 10 - 29)),
        None
    );
    assert_eq!(
        rate(Bse, IndexOption, ExchangeTxn, Buy, date!(2026 - 10 - 29)),
        Some(325_000)
    );
    assert_eq!(
        rate(Nse, IndexOption, ExchangeTxn, Buy, date!(2026 - 10 - 29)),
        Some(355_299)
    );
    assert_eq!(
        rate(Nse, IndexFuture, Stt, Sell, date!(2026 - 10 - 29)),
        Some(500_000)
    );
    assert_eq!(
        rate(Nse, IndexFuture, Stt, Sell, date!(2026 - 03 - 31)),
        None
    );
}

#[test]
fn a_lot_size_is_found_by_the_contract_s_expiry_not_the_trade_date() {
    let rows = [
        lot("NIFTY", 75, date!(2025 - 01 - 02)),
        lot("NIFTY", 65, date!(2026 - 01 - 06)),
        lot("SENSEX", 20, date!(2025 - 01 - 07)),
    ];
    let size = |underlying, expiry| {
        lot_size_in_force(&rows, underlying, InstrumentKind::IndexOption, expiry)
            .map(|row| row.lot_size)
    };
    assert_eq!(size("NIFTY", date!(2025 - 12 - 30)), Some(75));
    assert_eq!(size("NIFTY", date!(2026 - 01 - 06)), Some(65));
    assert_eq!(size("NIFTY", date!(2025 - 01 - 01)), None);
    assert_eq!(size("SENSEX", date!(2026 - 10 - 29)), Some(20));
    assert_eq!(size("BANKEX", date!(2026 - 10 - 29)), None);
    assert_eq!(
        lot_size_in_force(
            &rows,
            "NIFTY",
            InstrumentKind::IndexFuture,
            date!(2026 - 10 - 29)
        ),
        None
    );
}

#[test]
fn a_brokerage_plan_is_found_by_its_name_kind_and_date() {
    let plan = |id, per_order_paise, from| BrokeragePlanRow {
        id,
        name: "flat".to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        per_order_paise: Some(per_order_paise),
        pct_ppb: None,
        cap_paise: None,
        effective_from: from,
        verified: false,
    };
    let rows = [
        plan(1, 2_000, date!(2026 - 01 - 01)),
        plan(2, 2_500, date!(2026 - 10 - 01)),
    ];
    let found = |name, kind, date| brokerage_in_force(&rows, name, kind, date).map(|row| row.id);
    assert_eq!(
        found("flat", InstrumentKind::IndexOption, date!(2026 - 09 - 30)),
        Some(1)
    );
    assert_eq!(
        found("flat", InstrumentKind::IndexOption, date!(2026 - 10 - 01)),
        Some(2)
    );
    assert_eq!(
        found("flat", InstrumentKind::IndexOption, date!(2025 - 12 - 31)),
        None
    );
    assert_eq!(
        found("flat", InstrumentKind::IndexFuture, date!(2026 - 10 - 29)),
        None
    );
    assert_eq!(
        found("other", InstrumentKind::IndexOption, date!(2026 - 10 - 29)),
        None
    );
}

#[test]
fn every_column_value_is_named_as_the_schema_s_checks_name_it() {
    let segments: Vec<&str> = Segment::ALL.into_iter().map(Segment::name).collect();
    assert_eq!(segments, ["fo", "cm"]);
    let kinds: Vec<&str> = InstrumentKind::ALL
        .into_iter()
        .map(InstrumentKind::name)
        .collect();
    assert_eq!(
        kinds,
        [
            "index_option",
            "index_future",
            "stock_future",
            "stock_option",
            "equity",
            "equity_intraday",
            "equity_delivery"
        ]
    );
    let components: Vec<&str> = ChargeComponent::ALL
        .into_iter()
        .map(ChargeComponent::name)
        .collect();
    assert_eq!(
        components,
        [
            "stt",
            "stt_on_exercise",
            "exchange_txn",
            "sebi_fee",
            "stamp_duty",
            "ipft",
            "clearing",
            "gst"
        ]
    );
    let sides: Vec<&str> = ChargeSide::ALL.into_iter().map(ChargeSide::name).collect();
    assert_eq!(sides, ["buy", "sell", "both"]);
    let bases: Vec<&str> = ChargeBasis::ALL
        .into_iter()
        .map(ChargeBasis::name)
        .collect();
    assert_eq!(
        bases,
        [
            "premium_turnover",
            "turnover",
            "settlement_value",
            "charges"
        ]
    );
    for segment in Segment::ALL {
        assert_eq!(Segment::from_name(segment.name()), Some(segment));
    }
    for kind in InstrumentKind::ALL {
        assert_eq!(InstrumentKind::from_name(kind.name()), Some(kind));
    }
    for component in ChargeComponent::ALL {
        assert_eq!(
            ChargeComponent::from_name(component.name()),
            Some(component)
        );
    }
    for side in ChargeSide::ALL {
        assert_eq!(ChargeSide::from_name(side.name()), Some(side));
    }
    for basis in ChargeBasis::ALL {
        assert_eq!(ChargeBasis::from_name(basis.name()), Some(basis));
    }
    assert_eq!(Segment::from_name("FO"), None);
    assert_eq!(InstrumentKind::from_name("option"), None);
    assert_eq!(ChargeComponent::from_name("brokerage"), None);
    assert_eq!(ChargeSide::from_name("Buy"), None);
    assert_eq!(ChargeBasis::from_name(""), None);
}

fn of_kind(kind: InstrumentKind, row: LotSizeRow) -> LotSizeRow {
    LotSizeRow {
        instrument_kind: kind,
        ..row
    }
}

#[test]
fn an_equity_lot_is_in_force_by_date_and_its_earliest_row_stands_for_the_days_before_it() {
    let rows = vec![
        of_kind(
            InstrumentKind::Equity,
            lot("RELIANCE", 1, date!(2026 - 11 - 04)),
        ),
        of_kind(
            InstrumentKind::Equity,
            lot("RELIANCE", 2, date!(2026 - 12 - 01)),
        ),
    ];
    let size = |underlying: &str, on: Date| {
        lot_size_in_force(&rows, underlying, InstrumentKind::Equity, on).map(|row| row.lot_size)
    };
    assert_eq!(size("RELIANCE", date!(2025 - 01 - 02)), Some(1));
    assert_eq!(size("RELIANCE", date!(2026 - 11 - 04)), Some(1));
    assert_eq!(size("RELIANCE", date!(2026 - 11 - 30)), Some(1));
    assert_eq!(size("RELIANCE", date!(2026 - 12 - 01)), Some(2));
    assert_eq!(size("TCS", date!(2026 - 12 - 01)), None);
}

#[test]
fn a_contract_s_lot_never_stands_for_an_expiry_before_its_first() {
    let kinds = [
        InstrumentKind::IndexOption,
        InstrumentKind::IndexFuture,
        InstrumentKind::StockFuture,
    ];
    for kind in kinds {
        let rows = vec![of_kind(kind, lot("RELIANCE", 500, date!(2026 - 11 - 04)))];
        let found = lot_size_in_force(&rows, "RELIANCE", kind, date!(2026 - 11 - 03));
        assert_eq!(found, None, "{kind:?}");
    }
}
