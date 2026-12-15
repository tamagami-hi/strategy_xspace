use super::*;
use crate::results::json::write_json;
use crate::results::support::fill;

#[test]
fn a_run_without_the_file_reads_no_recorded_floor_and_a_written_one_reads_back() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(
        SaleFloors::read(folder.path()).unwrap(),
        SaleFloors::default()
    );
    let floor = FillFloor {
        tick_paise: 1,
        source: TickSource::NseRule,
    };
    let written = SaleFloors {
        floors: BTreeMap::from([(7, floor)]),
    };
    write_json(&folder.path().join(SALE_FLOORS_FILE), &written).unwrap();
    assert_eq!(SaleFloors::read(folder.path()).unwrap(), written);
    let text = std::fs::read_to_string(folder.path().join(SALE_FLOORS_FILE)).unwrap();
    assert!(
        text.contains("\"7\"") && text.contains("\"nse_rule\""),
        "{text}"
    );
}

#[test]
fn a_recorded_tick_floors_its_sale_and_an_unrecorded_index_option_sale_floors_at_5_paise() {
    let floors = SaleFloors {
        floors: BTreeMap::from([(
            7,
            FillFloor {
                tick_paise: 1,
                source: TickSource::Dhan,
            },
        )]),
    };
    let sold = |fill_id, fill_price| Fill {
        fill_price,
        ..fill(fill_id)
    };
    assert_eq!(
        floors.floor(&sold(7, 30), InstrumentKind::StockOption),
        Some(1)
    );
    assert_eq!(
        floors.floor(&sold(8, 30), InstrumentKind::IndexOption),
        Some(5)
    );
    assert_eq!(
        floors.floor(&sold(8, 3), InstrumentKind::IndexOption),
        Some(3)
    );
    assert_eq!(
        floors.floor(&sold(8, 30), InstrumentKind::StockOption),
        Some(1)
    );
    assert_eq!(
        floors.floor(&sold(7, 30), InstrumentKind::StockFuture),
        Some(1)
    );
    assert_eq!(
        floors.floor(&sold(8, 30), InstrumentKind::IndexFuture),
        None
    );
    assert_eq!(floors.floor(&sold(7, 30), InstrumentKind::Equity), None);
    let bought = Fill {
        side: Side::Buy,
        ..sold(7, 30)
    };
    assert_eq!(floors.floor(&bought, InstrumentKind::StockOption), None);
}

#[test]
fn a_purchase_reads_its_recorded_tick_or_its_kinds_and_is_never_floored() {
    let floors = SaleFloors {
        floors: BTreeMap::from([(
            7,
            FillFloor {
                tick_paise: 1,
                source: TickSource::Dhan,
            },
        )]),
    };
    let bought = |fill_id| Fill {
        side: Side::Buy,
        fill_price: 30,
        ..fill(fill_id)
    };
    assert_eq!(
        floors.tick_of(&bought(7), InstrumentKind::IndexOption),
        Some(1)
    );
    assert_eq!(
        floors.tick_of(&bought(8), InstrumentKind::IndexOption),
        Some(5)
    );
    assert_eq!(
        floors.tick_of(&bought(8), InstrumentKind::StockOption),
        Some(1)
    );
    assert_eq!(
        floors.tick_of(&bought(7), InstrumentKind::StockFuture),
        Some(1)
    );
    assert_eq!(
        floors.tick_of(&bought(8), InstrumentKind::StockFuture),
        None
    );
    assert_eq!(
        floors.tick_of(&bought(7), InstrumentKind::EquityIntraday),
        None
    );
    assert_eq!(floors.floor(&bought(7), InstrumentKind::StockOption), None);
}
