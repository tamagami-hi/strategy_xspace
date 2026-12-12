#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataMode {
    PerSecond,
    Ohlc,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Underlying {
    Index,
    Stock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamValue {
    Number(String),
    Percentage(String),
    Time(u32),
    Duration(u32),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub value: ParamValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Env {
    pub parameters: Vec<Param>,
    pub data_mode: Option<DataMode>,
    pub candle_seconds: u32,
    pub underlying: Underlying,
    pub leg_ids: Vec<String>,
}
