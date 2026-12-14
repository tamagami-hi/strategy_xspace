use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Code {
    SchemaVersion,
    UnknownField,
    Type,
    Session,
    TimeOrder,
    EntryWindow,
    EntryKind,
    NoLegs,
    TooManyLegs,
    LegId,
    LegNoSide,
    LegTwoSides,
    PerSideOnly,
    StrikeForNonOption,
    StockOption,
    ParamUnknown,
    ParamType,
    Sweep,
    Dte,
    Filter,
    Slippage,
    SlippageUnset,
    BarTimeframe,
    SeriesForMode,
    ExprParse,
    ExprType,
    IndicatorInput,
    Underlying,
    NotBacktestable,
    OneExpiry,
    DteNoSession,
    DteNoExpiry,
    FuturesFrom,
    SkipLegHedge,
}

impl Code {
    pub fn name(self) -> &'static str {
        match self {
            Self::SchemaVersion => "E_SCHEMA_VERSION",
            Self::UnknownField => "E_UNKNOWN_FIELD",
            Self::Type => "E_TYPE",
            Self::Session => "E_SESSION",
            Self::TimeOrder => "E_TIME_ORDER",
            Self::EntryWindow => "E_ENTRY_WINDOW",
            Self::EntryKind => "E_ENTRY_KIND",
            Self::NoLegs => "E_NO_LEGS",
            Self::TooManyLegs => "E_TOO_MANY_LEGS",
            Self::LegId => "E_LEG_ID",
            Self::LegNoSide => "E_LEG_NO_SIDE",
            Self::LegTwoSides => "E_LEG_TWO_SIDES",
            Self::PerSideOnly => "E_PER_SIDE_ONLY",
            Self::StrikeForNonOption => "E_STRIKE_FOR_NON_OPTION",
            Self::StockOption => "E_STOCK_OPTION",
            Self::ParamUnknown => "E_PARAM_UNKNOWN",
            Self::ParamType => "E_PARAM_TYPE",
            Self::Sweep => "E_SWEEP",
            Self::Dte => "E_DTE",
            Self::Filter => "E_FILTER",
            Self::Slippage => "E_SLIPPAGE",
            Self::SlippageUnset => "W_SLIPPAGE_UNSET",
            Self::BarTimeframe => "E_BAR_TIMEFRAME",
            Self::SeriesForMode => "E_SERIES_FOR_MODE",
            Self::ExprParse => "E_EXPR_PARSE",
            Self::ExprType => "E_EXPR_TYPE",
            Self::IndicatorInput => "E_INDICATOR_INPUT",
            Self::Underlying => "E_UNDERLYING",
            Self::NotBacktestable => "W_NOT_BACKTESTABLE",
            Self::OneExpiry => "W_ONE_EXPIRY",
            Self::DteNoSession => "W_DTE_NO_SESSION",
            Self::DteNoExpiry => "W_DTE_NO_EXPIRY",
            Self::FuturesFrom => "W_FUTURES_FROM",
            Self::SkipLegHedge => "W_SKIP_LEG_HEDGE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub path: String,
    pub message: String,
}

impl Issue {
    pub fn new(code: Code, path: &Pointer, message: impl Into<String>) -> Self {
        Self {
            code: code.name(),
            path: path.text(),
            message: message.into(),
        }
    }

    pub fn is_warning(&self) -> bool {
        self.code.starts_with("W_")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pointer(Vec<String>);

impl Pointer {
    pub fn root() -> Self {
        Self::default()
    }

    pub fn key(&self, key: &str) -> Self {
        let mut next = self.clone();
        next.0.push(key.replace('~', "~0").replace('/', "~1"));
        next
    }

    pub fn index(&self, index: usize) -> Self {
        let mut next = self.clone();
        next.0.push(index.to_string());
        next
    }

    pub fn text(&self) -> String {
        self.0.iter().map(|part| format!("/{part}")).collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/issue.rs"]
mod tests;
