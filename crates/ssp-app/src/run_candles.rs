use serde_json::{Value, json};
use ssp_core::backtest::CandleRun;
use ssp_core::candles::iv::IvForm;
use ssp_core::candles::path::PathOrder;
use std::path::Path;

pub const PATH: &str = "path";
pub const SLIPPAGE: &str = "slippage_paise";
pub const IV: &str = "iv";
pub const PATH_NAMES: &str = "colour, low_first or high_first";
pub const SLIPPAGE_WORDS: &str = "a whole number of paise, 0 or more";
pub const IV_NAMES: &str = "fyers, black76 or black76_frames";
const PATHS: [PathOrder; 3] = [PathOrder::Colour, PathOrder::LowFirst, PathOrder::HighFirst];
const IV_FORMS: [IvForm; 3] = [IvForm::Fyers, IvForm::Black76, IvForm::Black76Frames];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunCandles {
    pub path: PathOrder,
    pub slippage_paise: u32,
    pub iv: Option<IvForm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusal {
    pub member: &'static str,
    pub problem: &'static str,
}

pub fn path_named(name: &str) -> Option<PathOrder> {
    PATHS.into_iter().find(|path| path.name() == name)
}

pub fn iv_named(name: &str) -> Option<IvForm> {
    IV_FORMS.into_iter().find(|form| form.name() == name)
}

pub fn slippage_of(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|paise| u32::try_from(paise).ok())
}

fn iv_of(value: Option<&Value>) -> Option<Option<IvForm>> {
    match value {
        None | Some(Value::Null) => Some(None),
        Some(form) => form.as_str().and_then(iv_named).map(Some),
    }
}

impl RunCandles {
    pub fn parse(value: &Value) -> Result<Self, Vec<Refusal>> {
        let path = value.get(PATH).and_then(Value::as_str).and_then(path_named);
        let slippage_paise = value.get(SLIPPAGE).and_then(slippage_of);
        let iv = iv_of(value.get(IV));
        if let (Some(path), Some(slippage_paise), Some(iv)) = (path, slippage_paise, iv) {
            return Ok(Self {
                path,
                slippage_paise,
                iv,
            });
        }
        let refused = [
            (path.is_none(), PATH, PATH_NAMES),
            (slippage_paise.is_none(), SLIPPAGE, SLIPPAGE_WORDS),
            (iv.is_none(), IV, IV_NAMES),
        ];
        Err(refused
            .into_iter()
            .filter(|(missing, _, _)| *missing)
            .map(|(_, member, problem)| Refusal { member, problem })
            .collect())
    }

    pub fn stored(&self) -> Value {
        json!({
            PATH: self.path.name(),
            SLIPPAGE: self.slippage_paise,
            IV: self.iv.map(IvForm::name),
        })
    }

    pub fn on<'a>(&self, root: &'a Path, dhan: Option<&'a Path>) -> CandleRun<'a> {
        CandleRun {
            root,
            path: self.path,
            slippage_paise: self.slippage_paise,
            iv: self.iv,
            dhan,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/run_candles.rs"]
mod tests;
