use crate::candles::path_day::FrameGrid;
use crate::candles::read::ChainDay;
use crate::candles::stock_matrix::StockMinutes;

#[derive(Debug)]
pub enum CandleCells {
    Chain(ChainDay),
    Stock {
        minutes: Option<StockMinutes>,
        chain: Option<ChainDay>,
        grid: FrameGrid,
    },
}
