use serde_json::{Value, json};
use ssp_core::backtest::{CandleRun, Prefer};
use ssp_core::candles::delta::DeltaForm;
use ssp_core::candles::iv::IvForm;
use ssp_core::candles::path::PathOrder;
use std::path::Path;

pub const PATH: &str = "path";
pub const SLIPPAGE: &str = "slippage_paise";
pub const IV: &str = "iv";
pub const DELTA: &str = "delta";
pub const PREFER: &str = "prefer";
pub const PREFER_NAMES: &str = "seconds or minutes";
pub const PATH_NAMES: &str = "adverse, low_first or high_first";
pub const WITHDRAWN_PATH: &str = "colour";
pub const PATH_WITHDRAWN: &str = "colour is withdrawn, since it read each minute's close (SIM-33): adverse, low_first or high_first";
pub const SLIPPAGE_WORDS: &str = "a whole number of paise, 0 or more";
pub const IV_NAMES: &str = "fyers, black76 or black76_frames";
pub const DELTA_NAMES: &str = "black76 or fyers";
pub const NEW_DELTA: DeltaForm = DeltaForm::Black76;
pub const STORED_DELTA: DeltaForm = DeltaForm::Fyers;
const PATHS: [PathOrder; 3] = [
    PathOrder::Adverse,
    PathOrder::LowFirst,
    PathOrder::HighFirst,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunCandles {
    pub path: PathOrder,
    pub slippage_paise: u32,
    pub iv: Option<IvForm>,
    pub delta: DeltaForm,
    pub prefer: Option<Prefer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusal {
    pub member: &'static str,
    pub problem: &'static str,
}

pub fn path_named(name: &str) -> Option<PathOrder> {
    PATHS.into_iter().find(|path| path.name() == name)
}

pub fn stored_path_named(name: &str) -> Option<PathOrder> {
    path_named(name).or((name == WITHDRAWN_PATH).then_some(PathOrder::Adverse))
}

pub fn iv_named(name: &str) -> Option<IvForm> {
    IvForm::from_name(name)
}

pub fn delta_named(name: &str) -> Option<DeltaForm> {
    DeltaForm::from_name(name)
}

pub fn slippage_of(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|paise| u32::try_from(paise).ok())
}

fn named_or_absent<T>(value: Option<&Value>, named: fn(&str) -> Option<T>) -> Option<Option<T>> {
    match value {
        None | Some(Value::Null) => Some(None),
        Some(given) => given.as_str().and_then(named).map(Some),
    }
}

impl RunCandles {
    pub fn parse(value: &Value) -> Result<Self, Vec<Refusal>> {
        Self::parse_by(value, (path_named, NEW_DELTA))
    }

    pub fn parse_stored(value: &Value) -> Result<Self, Vec<Refusal>> {
        Self::parse_by(value, (stored_path_named, STORED_DELTA))
    }

    fn parse_by(
        value: &Value,
        (named, absent_delta): (fn(&str) -> Option<PathOrder>, DeltaForm),
    ) -> Result<Self, Vec<Refusal>> {
        let given = value.get(PATH).and_then(Value::as_str);
        let path = given.and_then(named);
        let slippage_paise = value.get(SLIPPAGE).and_then(slippage_of);
        let iv = named_or_absent(value.get(IV), iv_named);
        let delta = named_or_absent(value.get(DELTA), delta_named)
            .map(|named| named.unwrap_or(absent_delta));
        let prefer = named_or_absent(value.get(PREFER), Prefer::from_name);
        if let (Some(path), Some(slippage_paise), Some(iv), Some(delta), Some(prefer)) =
            (path, slippage_paise, iv, delta, prefer)
        {
            return Ok(Self {
                path,
                slippage_paise,
                iv,
                delta,
                prefer,
            });
        }
        let path_problem = match given {
            Some(WITHDRAWN_PATH) => PATH_WITHDRAWN,
            _ => PATH_NAMES,
        };
        let refused = [
            (path.is_none(), PATH, path_problem),
            (slippage_paise.is_none(), SLIPPAGE, SLIPPAGE_WORDS),
            (iv.is_none(), IV, IV_NAMES),
            (delta.is_none(), DELTA, DELTA_NAMES),
            (prefer.is_none(), PREFER, PREFER_NAMES),
        ];
        Err(refused
            .into_iter()
            .filter(|(missing, _, _)| *missing)
            .map(|(_, member, problem)| Refusal { member, problem })
            .collect())
    }

    pub fn stored(&self) -> Value {
        let mut stored = json!({
            PATH: self.path.name(),
            SLIPPAGE: self.slippage_paise,
            IV: self.iv.map(IvForm::name),
            DELTA: self.delta.name(),
        });
        if let Some(prefer) = self.prefer {
            stored[PREFER] = json!(prefer.name());
        }
        stored
    }

    pub fn first(&self) -> Prefer {
        self.prefer.unwrap_or(Prefer::Seconds)
    }

    pub fn on<'a>(&self, root: &'a Path, dhan: Option<&'a Path>) -> CandleRun<'a> {
        CandleRun {
            root,
            path: self.path,
            slippage_paise: self.slippage_paise,
            iv: self.iv,
            delta: self.delta,
            dhan,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/run_candles.rs"]
mod tests;
