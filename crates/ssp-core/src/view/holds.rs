use super::Holds;
use crate::archive::chain::day::DayColumns;
use crate::archive::matrix::day::MatrixDay;
use crate::candles::built::Built;
use crate::candles::delta::CandleDelta;
use crate::candles::iv::CandleIv;
use crate::candles::minutes::CandleMinutes;
use crate::candles::path_source::Walked;
use crate::candles::stock_source::Settlement;
use crate::candles::stock_traded::StockTraded;
use crate::clock::sources::SourceDays;
use std::sync::Arc;
use time::Date;

impl Holds for Arc<DayColumns> {
    fn date(&self) -> Date {
        DayColumns::date(self)
    }

    fn chain(&self) -> Option<&DayColumns> {
        Some(self)
    }

    fn matrices(&self) -> &[MatrixDay] {
        &[]
    }
}

impl Holds for Arc<SourceDays> {
    fn date(&self) -> Date {
        SourceDays::date(self)
    }

    fn chain(&self) -> Option<&DayColumns> {
        SourceDays::chain(self)
    }

    fn matrices(&self) -> &[MatrixDay] {
        SourceDays::matrices(self)
    }

    fn is_from_store(&self) -> bool {
        SourceDays::is_from_store(self)
    }

    fn candle_iv(&self) -> Option<&CandleIv> {
        SourceDays::candle_iv(self)
    }

    fn candle_delta(&self) -> Option<&CandleDelta> {
        SourceDays::candle_delta(self)
    }

    fn candle_minutes(&self) -> Option<&CandleMinutes> {
        SourceDays::candle_minutes(self)
    }

    fn stock_traded(&self) -> Option<&StockTraded> {
        SourceDays::stock_traded(self)
    }

    fn spot_unread(&self) -> Option<&str> {
        SourceDays::spot_unread(self)
    }

    fn chain_unread(&self) -> Option<&str> {
        SourceDays::chain_unread(self)
    }

    fn settlement(&self) -> Option<&Settlement> {
        SourceDays::settlement(self)
    }

    fn walked(&self) -> Option<Walked> {
        SourceDays::walked(self)
    }

    fn built(&self) -> Option<&Built> {
        SourceDays::built(self)
    }
}
