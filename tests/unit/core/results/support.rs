use crate::instrument::InstrumentKey;
use crate::results::daily::{DailyRow, DataSource, DayStatus};
use crate::results::fills::{ChargeComponents, DecisionPrices, Fill, FillReason, Side};
use crate::results::settings::DayOfWeek;
use crate::results::trades::{OptionType, Trade};
use std::collections::BTreeMap;
use time::macros::date;

pub const NANO: i128 = 1_000_000_000;

pub const MM_CALL: &str = "SOPT:NFO:M&M:2026-12-29:350000:CE";

pub fn key(text: &str) -> InstrumentKey {
    InstrumentKey::parse(text).unwrap()
}

pub fn key_column(path: &std::path::Path) -> Vec<Option<String>> {
    use arrow::array::{Array, AsArray};
    let file = std::fs::File::open(path).unwrap();
    let reader = parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder::try_new(file)
        .unwrap()
        .build()
        .unwrap();
    let mut texts = Vec::new();
    for batch in reader {
        let batch = batch.unwrap();
        let column = batch.column_by_name("key").unwrap().as_string::<i32>();
        texts.extend(
            (0..column.len())
                .map(|row| column.is_valid(row).then(|| column.value(row).to_string())),
        );
    }
    texts
}

pub fn charges() -> ChargeComponents {
    ChargeComponents {
        stt: Some(975 * NANO),
        stt_on_exercise: Some(0),
        exchange_txn: Some(230_955_740_000),
        sebi_fee: Some(650_000_000),
        stamp_duty: Some(0),
        ipft: Some(650_000),
        clearing: Some(0),
        brokerage: Some(2_000 * NANO),
        gst: Some(401_189_772_000),
    }
}

pub fn fill(fill_id: u32) -> Fill {
    Fill {
        fill_id,
        ts: 1_793_158_201_000,
        date: date!(2026 - 10 - 29),
        decision_ts: 1_793_158_200_000,
        key: key("OPT:NFO:NIFTY:2026-11-03:2420000:CE"),
        leg: 0,
        side: Side::Sell,
        opens: true,
        quantity: 65,
        lots: 1,
        lot_size: 65,
        lot_size_verified: false,
        fill_price: 10_140,
        decision: DecisionPrices {
            ltp: Some(10_170),
            bid: Some(10_150),
            ask: Some(10_190),
        },
        spread_slippage: Some(1_950),
        charges: charges(),
        fill_delay_seconds: 0,
        filled_at_decision_touch: false,
        unfilled_at_close: false,
        displayed_qty: Some(1_800),
        exceeded_displayed_qty: false,
        settlement_approximate: false,
        reason: FillReason::Entry,
    }
}

pub fn unknown_fill(fill_id: u32) -> Fill {
    Fill {
        side: Side::Buy,
        opens: false,
        decision: DecisionPrices {
            ltp: None,
            bid: None,
            ask: Some(12_710),
        },
        spread_slippage: None,
        charges: ChargeComponents {
            stt: None,
            ..charges()
        },
        fill_delay_seconds: 3,
        filled_at_decision_touch: true,
        unfilled_at_close: true,
        displayed_qty: None,
        exceeded_displayed_qty: true,
        settlement_approximate: true,
        reason: FillReason::StopLoss,
        ..fill(fill_id)
    }
}

pub fn trade(trade_id: u32) -> Trade {
    Trade {
        trade_id,
        leg: 1,
        key: key("OPT:NFO:NIFTY:2026-11-03:2500000:PE"),
        underlying: "NIFTY".to_string(),
        option_type: Some(OptionType::Pe),
        strike: Some(2_500_000),
        expiry: Some(date!(2026 - 11 - 03)),
        dte: Some(5),
        entry_ts: 1_793_158_201_000,
        exit_ts: Some(1_793_180_101_000),
        entry_date: date!(2026 - 10 - 29),
        weekday: DayOfWeek::Thu,
        side: Side::Sell,
        quantity: 65,
        entry_price: 9_685,
        exit_price: Some(8_000),
        gross_pnl: Some(109_525),
        spread_slippage: Some(1_625),
        charges: Some(5_012_345_678_901),
        net_pnl: Some(104_512_654_321_099),
        mae: -12_000,
        mfe: 30_000,
        holding_seconds: Some(21_900),
        exit_reason: FillReason::TimeExit,
        re_entry_count: 0,
        entry_fill_id: 1,
        exit_fill_id: Some(5),
        vix_entry: Some(1_525),
    }
}

pub fn open_trade(trade_id: u32) -> Trade {
    Trade {
        option_type: None,
        strike: None,
        expiry: None,
        dte: None,
        exit_ts: None,
        exit_price: None,
        gross_pnl: None,
        spread_slippage: None,
        charges: None,
        net_pnl: None,
        holding_seconds: None,
        exit_fill_id: None,
        vix_entry: None,
        side: Side::Buy,
        ..trade(trade_id)
    }
}

pub fn day() -> DailyRow {
    DailyRow {
        date: date!(2026 - 10 - 29),
        status: DayStatus::Traded,
        trades: 3,
        gross_pnl: Some(150_000),
        spread_slippage: Some(4_200),
        charges: Some(14_100),
        net_pnl: Some(135_900),
        max_open_profit: 160_000,
        max_open_loss: -45_000,
        max_profit_ts: Some(1_793_170_000_000),
        max_loss_ts: Some(1_793_160_000_000),
        dte_nearest: Some(5),
        weekday: DayOfWeek::Thu,
        first_entry_ts: Some(1_793_158_200_000),
        vix_open: Some(1_510),
        vix_entry: Some(1_525),
        vix_close: Some(1_480),
        regime_labels: BTreeMap::from([
            ("trend".to_string(), "up".to_string()),
            ("vix_bucket".to_string(), "mid".to_string()),
        ]),
        spot_open: Some(2_498_735),
        spot_close: Some(2_501_000),
        gaps: 2,
        data_source: Some(DataSource::Archive),
    }
}

pub fn gap_day() -> DailyRow {
    DailyRow {
        date: date!(2026 - 10 - 30),
        status: DayStatus::NoData,
        trades: 0,
        gross_pnl: None,
        spread_slippage: None,
        charges: None,
        net_pnl: None,
        max_open_profit: 0,
        max_open_loss: 0,
        max_profit_ts: None,
        max_loss_ts: None,
        dte_nearest: None,
        weekday: DayOfWeek::Fri,
        first_entry_ts: None,
        vix_open: None,
        vix_entry: None,
        vix_close: None,
        regime_labels: BTreeMap::new(),
        spot_open: None,
        spot_close: None,
        gaps: 0,
        data_source: None,
    }
}
