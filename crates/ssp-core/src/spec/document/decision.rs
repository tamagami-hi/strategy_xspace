use crate::spec::series::BarTimeframe;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub enum DecisionBars {
    #[serde(rename = "1m")]
    M1,
    #[serde(rename = "3m")]
    M3,
    #[serde(rename = "5m")]
    M5,
    #[serde(rename = "10m")]
    M10,
    #[serde(rename = "15m")]
    M15,
    #[serde(rename = "30m")]
    M30,
    #[serde(rename = "60m")]
    M60,
}

impl DecisionBars {
    pub const CHOICES: [(&'static str, Self); 7] = [
        ("1m", Self::M1),
        ("3m", Self::M3),
        ("5m", Self::M5),
        ("10m", Self::M10),
        ("15m", Self::M15),
        ("30m", Self::M30),
        ("60m", Self::M60),
    ];

    pub fn bar(self) -> BarTimeframe {
        match self {
            Self::M1 => BarTimeframe::M1,
            Self::M3 => BarTimeframe::M3,
            Self::M5 => BarTimeframe::M5,
            Self::M10 => BarTimeframe::M10,
            Self::M15 => BarTimeframe::M15,
            Self::M30 => BarTimeframe::M30,
            Self::M60 => BarTimeframe::M60,
        }
    }
}
