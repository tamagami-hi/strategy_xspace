use super::super::{ChargeStandIn, LotStandIn, NoLot, StandIns};
use crate::exchange::Exchange;
use crate::tables::{ChargeBasis, ChargeComponent, ChargeSide, InstrumentKind};
use time::Date;
use time::macros::date;

fn lot() -> LotStandIn {
    LotStandIn {
        row: 8,
        underlying: "BANKNIFTY".to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        lot_size: 40,
        row_lot_size: 40,
        first_expiry: date!(2018 - 10 - 11),
        before: Vec::new(),
        proposed: Vec::new(),
        from: date!(2018 - 01 - 25),
        to: date!(2018 - 10 - 04),
    }
}

fn charge(
    component: ChargeComponent,
    side: ChargeSide,
    basis: ChargeBasis,
    rate_ppb: i64,
) -> ChargeStandIn {
    ChargeStandIn {
        row: 1,
        exchange: Exchange::Nse,
        instrument_kind: InstrumentKind::StockOption,
        component,
        side,
        basis,
        rate_ppb,
        effective_from: date!(2019 - 04 - 01),
        from: date!(2018 - 10 - 10),
        to: date!(2019 - 03 - 29),
    }
}

fn said(lot_sizes: Vec<LotStandIn>, charges: Vec<ChargeStandIn>) -> Vec<String> {
    let stand_ins = StandIns {
        lot_sizes,
        charges,
        no_lot: Vec::new(),
    };
    stand_ins.sentences("INFY")
}

#[test]
fn a_lot_names_its_underlying_its_value_its_true_date_and_the_contracts_it_served() {
    assert_eq!(
        said(vec![lot()], Vec::new()),
        [
            "Stand-in lot size: BANKNIFTY options 40, really from the contract expiring 2018-10-11, used for contracts expiring 2018-01-25 to 2018-10-04"
        ]
    );
    let one = LotStandIn {
        instrument_kind: InstrumentKind::IndexFuture,
        from: date!(2018 - 10 - 04),
        ..lot()
    };
    assert_eq!(
        said(vec![one], Vec::new()),
        [
            "Stand-in lot size: BANKNIFTY futures 40, really from the contract expiring 2018-10-11, used for the contract expiring 2018-10-04"
        ]
    );
}

#[test]
fn a_lot_put_on_an_older_scale_names_the_row_s_own_lot_and_every_event() {
    let halved = LotStandIn {
        lot_size: 20,
        before: vec!["1:1 bonus of 2018-10-08".to_string()],
        ..lot()
    };
    assert_eq!(
        said(vec![halved], Vec::new()),
        [
            "Stand-in lot size: BANKNIFTY options 20, really 40 from the contract expiring 2018-10-11, after its 1:1 bonus of 2018-10-08, used for contracts expiring 2018-01-25 to 2018-10-04"
        ]
    );
    let twice = LotStandIn {
        lot_size: 4,
        before: vec![
            "5-for-1 split of 2018-09-03".to_string(),
            "1:1 bonus of 2018-10-08".to_string(),
        ],
        ..lot()
    };
    let words = twice.sentence();
    let events = "after its 5-for-1 split of 2018-09-03 and its 1:1 bonus of 2018-10-08, used";
    assert!(words.contains(events), "{words}");
}

#[test]
fn an_event_only_proposed_is_named_as_not_taken_off_the_lot() {
    let lot = LotStandIn {
        proposed: vec!["1:1 bonus of 2018-10-08".to_string()],
        ..lot()
    };
    assert_eq!(
        lot.sentence(),
        "Stand-in lot size: BANKNIFTY options 40, really from the contract expiring 2018-10-11, used for contracts expiring 2018-01-25 to 2018-10-04; its 1:1 bonus of 2018-10-08 is proposed and not confirmed, so it is not taken off this lot"
    );
}

#[test]
fn contracts_no_lot_can_serve_are_named_with_the_event_in_the_way() {
    let gap = NoLot {
        underlying: "VEDL".to_string(),
        instrument_kind: InstrumentKind::StockFuture,
        first_expiry: date!(2026 - 05 - 26),
        before: "demerger of 2026-04-30".to_string(),
        first_day: date!(2026 - 04 - 30),
        from: date!(2019 - 01 - 31),
        to: date!(2026 - 04 - 28),
    };
    assert_eq!(
        gap.sentence(),
        "No lot size for VEDL futures, contracts expiring 2019-01-31 to 2026-04-28: the first one entered, from the contract expiring 2026-05-26, cannot be carried back over its demerger of 2026-04-30, so every day that trades one of them is left out too"
    );
}

#[test]
fn charges_of_one_kind_and_true_date_are_one_sentence_with_every_rate() {
    let mut buy = charge(
        ChargeComponent::StampDuty,
        ChargeSide::Buy,
        ChargeBasis::PremiumTurnover,
        30_000,
    );
    buy.effective_from = date!(2020 - 07 - 01);
    buy.to = date!(2020 - 06 - 30);
    let found = said(
        Vec::new(),
        vec![
            charge(
                ChargeComponent::Stt,
                ChargeSide::Sell,
                ChargeBasis::PremiumTurnover,
                500_000,
            ),
            buy,
            charge(
                ChargeComponent::Stt,
                ChargeSide::Both,
                ChargeBasis::SettlementValue,
                1_000_000,
            ),
            charge(
                ChargeComponent::ExchangeTxn,
                ChargeSide::Both,
                ChargeBasis::PremiumTurnover,
                355_299,
            ),
            charge(
                ChargeComponent::Gst,
                ChargeSide::Both,
                ChargeBasis::Charges,
                180_000_000,
            ),
            charge(
                ChargeComponent::Ipft,
                ChargeSide::Both,
                ChargeBasis::PremiumTurnover,
                1,
            ),
        ],
    );
    assert_eq!(
        found,
        [
            "Stand-in charges: INFY, NSE stock options, really from 2019-04-01, used for the days 2018-10-10 to 2019-03-29: STT 0.05% (sell), STT at settlement 0.1%, exchange charges 0.0355299%, GST 18%, IPFT 0.0000001%",
            "Stand-in charge: INFY, NSE stock options, really from 2020-07-01, used for the days 2018-10-10 to 2020-06-30: stamp duty 0.003% (buy)",
        ]
    );
}

#[test]
fn a_single_day_is_named_alone() {
    let day: Date = date!(2019 - 03 - 29);
    let one = ChargeStandIn {
        from: day,
        ..charge(
            ChargeComponent::SttOnExercise,
            ChargeSide::Buy,
            ChargeBasis::SettlementValue,
            1_250_000,
        )
    };
    assert_eq!(
        said(Vec::new(), vec![one]),
        [
            "Stand-in charge: INFY, NSE stock options, really from 2019-04-01, used for the day 2019-03-29: STT on exercise 0.125% (buy)"
        ]
    );
}

#[test]
fn stand_ins_read_back_as_they_were_written_and_nothing_is_written_for_none() {
    let kept = StandIns {
        lot_sizes: vec![lot()],
        charges: vec![charge(
            ChargeComponent::Stt,
            ChargeSide::Sell,
            ChargeBasis::PremiumTurnover,
            500_000,
        )],
        no_lot: Vec::new(),
    };
    let text = serde_json::to_value(&kept).unwrap();
    assert_eq!(text["lot_sizes"][0]["instrument_kind"], "index_option");
    assert_eq!(text["lot_sizes"][0]["first_expiry"], "2018-10-11");
    assert_eq!(text["charges"][0]["component"], "stt");
    assert_eq!(serde_json::from_value::<StandIns>(text).unwrap(), kept);
    assert_eq!(
        serde_json::to_value(StandIns::default()).unwrap(),
        serde_json::json!({})
    );
    assert!(StandIns::default().is_empty() && !kept.is_empty());
}
