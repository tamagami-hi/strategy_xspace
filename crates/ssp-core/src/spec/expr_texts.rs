use super::decimal::{span_seconds, time_of_day};
use super::document::{Document, Entry, ExitCondition, LegLevel, Underlying as Traded};
use super::issue::{Code, Issue, Pointer};
use super::levels::Bound;
use super::series::{BarTimeframe, DataMode as RunMode};
use super::values::ParamValue as Declared;
use crate::backtest::matrix::trades_options;
use crate::candles::names::Timeframe as CandleTimeframe;
use crate::expr::{
    DataMode, E_EXPR_PARSE, E_EXPR_TYPE, E_SERIES_FOR_MODE, Env, Param, ParamValue, Program,
    Underlying, ValueType, compile,
};
use crate::sweep::declared::declared as sweep_values;

const MOST_SWEPT: usize = 10_000;

fn declared(name: &str, value: &Declared) -> Param {
    let value = match value {
        Declared::Number(text) => ParamValue::Number(text.clone()),
        Declared::Text(text) => match (time_of_day(text), span_seconds(text)) {
            (Some(time), _) => {
                let (hour, minute, second) = time.as_hms();
                let seconds = u32::from(hour) * 3_600 + u32::from(minute) * 60 + u32::from(second);
                ParamValue::Time(seconds)
            }
            (None, Some(span)) => ParamValue::Duration(span as u32),
            (None, None) => ParamValue::Text(text.clone()),
        },
    };
    Param {
        name: name.to_string(),
        value,
    }
}

const ONE_MINUTE_CANDLE: u32 = 60;

pub fn env_of(document: &Document) -> Env {
    Env {
        parameters: document
            .parameters
            .iter()
            .map(|(name, parameter)| declared(name, &parameter.value))
            .collect(),
        data_mode: None,
        candle_seconds: ONE_MINUTE_CANDLE,
        underlying: match document.underlying {
            Traded::Index { .. } => Underlying::Index,
            Traded::Stock { .. } => Underlying::Stock,
        },
        leg_ids: document.every_leg().map(|leg| leg.id.clone()).collect(),
    }
}

pub fn run_env(document: &Document, mode: RunMode, timeframe: Option<BarTimeframe>) -> Env {
    let data_mode = match mode {
        RunMode::PerSecond => DataMode::PerSecond,
        RunMode::Ohlc => DataMode::Ohlc,
        RunMode::Hybrid => DataMode::Hybrid,
    };
    Env {
        data_mode: Some(data_mode),
        candle_seconds: candle_seconds(timeframe),
        ..env_of(document)
    }
}

pub fn candle_seconds(timeframe: Option<BarTimeframe>) -> u32 {
    timeframe
        .and_then(CandleTimeframe::of_bar)
        .map_or(0, |candle| candle.step_seconds() as u32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Entry,
    Exit(Option<usize>),
    Level(usize, Bound),
}

pub(super) struct Text<'d> {
    pub(super) path: Pointer,
    pub(super) text: &'d str,
    pub(super) role: Role,
}

fn level_text<'d>(
    level: Option<&'d LegLevel>,
    at: Pointer,
    index: usize,
    bound: Bound,
) -> Option<Text<'d>> {
    match level {
        Some(LegLevel::ExprAtEntry { expr, .. }) => Some(Text {
            path: at.key("expr"),
            text: expr,
            role: Role::Level(index, bound),
        }),
        _ => None,
    }
}

fn level_texts(document: &Document) -> Vec<Text<'_>> {
    let (legs, lazy) = (document.legs.len(), Pointer::root().key("lazy_legs"));
    document
        .every_leg()
        .enumerate()
        .flat_map(|(index, leg)| {
            let at = match index.checked_sub(legs) {
                None => Pointer::root().key("legs").index(index),
                Some(later) => lazy.index(later),
            }
            .key("risk");
            let stop = leg.risk.stop_loss.as_ref();
            let target = leg.risk.target.as_ref();
            [
                level_text(stop, at.key("stop_loss"), index, Bound::Stop),
                level_text(target, at.key("target"), index, Bound::Target),
            ]
        })
        .flatten()
        .collect()
}

fn entry_texts(document: &Document) -> Vec<Text<'_>> {
    let entry = Pointer::root().key("entry");
    match &document.entry {
        Entry::Condition { expr, .. } => vec![Text {
            path: entry.key("expr"),
            text: expr,
            role: Role::Entry,
        }],
        Entry::ConditionSides { sides, .. } => sides
            .iter()
            .enumerate()
            .map(|(index, side)| Text {
                path: entry.key("sides").index(index).key("expr"),
                text: &side.expr,
                role: Role::Entry,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn exit_texts<'d>(
    exits: &'d [ExitCondition],
    path: &Pointer,
    owner: Option<usize>,
) -> impl Iterator<Item = Text<'d>> {
    exits.iter().enumerate().map(move |(index, exit)| Text {
        path: path.index(index).key("expr"),
        text: &exit.expr,
        role: Role::Exit(owner),
    })
}

fn side_exit_texts(document: &Document) -> Vec<Text<'_>> {
    let Entry::ConditionSides { sides, .. } = &document.entry else {
        return Vec::new();
    };
    let root = Pointer::root().key("entry").key("sides");
    let each = sides.iter().enumerate().flat_map(|(at, side)| {
        let path = root.index(at).key("exit_conditions");
        exit_texts(&side.exit_conditions, &path, Some(at)).collect::<Vec<_>>()
    });
    each.collect()
}

pub(super) fn texts(document: &Document) -> Vec<Text<'_>> {
    let exits = Pointer::root().key("exit_conditions");
    entry_texts(document)
        .into_iter()
        .chain(exit_texts(&document.exit_conditions, &exits, None))
        .chain(side_exit_texts(document))
        .chain(level_texts(document))
        .collect()
}

fn code_of(code: &str) -> Code {
    match code {
        E_EXPR_PARSE => Code::ExprParse,
        E_EXPR_TYPE => Code::ExprType,
        E_SERIES_FOR_MODE => Code::SeriesForMode,
        _ => Code::IndicatorInput,
    }
}

fn opens_no_chain(document: &Document) -> Option<String> {
    let Traded::Stock { symbol } = &document.underlying else {
        return None;
    };
    (!trades_options(document)).then(|| {
        format!(
            "it reads an option chain (an option, a straddle, their IV or a put-call ratio), which a stock strategy ({symbol}) with no option leg does not open"
        )
    })
}

pub fn expression_issues(document: &Document) -> Vec<Issue> {
    let env = env_of(document);
    let mut issues = Vec::new();
    for Text { path, text, role } in texts(document) {
        match compile(text, &env) {
            Err(errors) => issues.extend(errors.into_iter().map(|error| {
                let message = format!("at {}: {}", error.offset, error.message);
                Issue::new(code_of(error.code), &path, message)
            })),
            Ok(program) => {
                if program.reads_option_chain()
                    && let Some(message) = opens_no_chain(document)
                {
                    issues.push(Issue::new(Code::StockOption, &path, message));
                }
                let is_level = matches!(role, Role::Level(..));
                let result = program.result_type();
                let numeric = matches!(result, ValueType::Price | ValueType::Number);
                if is_level && !numeric {
                    let message = "a level's expression is a number of paise";
                    issues.push(Issue::new(Code::ExprType, &path, message));
                }
                if !is_level && result != ValueType::Bool {
                    let message = "a condition is true or false";
                    issues.push(Issue::new(Code::ExprType, &path, message));
                }
            }
        }
    }
    issues
}

pub fn candle_issues(document: &Document, timeframe: Option<BarTimeframe>) -> Vec<Issue> {
    let env = Env {
        data_mode: Some(DataMode::Ohlc),
        candle_seconds: candle_seconds(timeframe),
        ..env_of(document)
    };
    let refused = |error: &crate::expr::ExprError| error.code == E_SERIES_FOR_MODE;
    texts(document)
        .into_iter()
        .flat_map(|Text { path, text, .. }| {
            let errors = compile(text, &env).err().unwrap_or_default();
            let found = errors.into_iter().filter(refused).map(move |error| {
                let message = format!("at {}: {}", error.offset, error.message);
                Issue::new(Code::SeriesForMode, &path, message)
            });
            found.collect::<Vec<_>>()
        })
        .collect()
}

fn with_value(env: &Env, name: &str, value: &Declared) -> Env {
    let swept = declared(name, value);
    let parameters = env.parameters.iter().map(|parameter| {
        if parameter.name == name {
            swept.clone()
        } else {
            parameter.clone()
        }
    });
    Env {
        parameters: parameters.collect(),
        ..env.clone()
    }
}

pub fn sweep_issues(document: &Document) -> Vec<Issue> {
    let env = env_of(document);
    let mut texts = texts(document);
    texts.retain(|text| compile(text.text, &env).is_ok());
    let Ok(swept) = sweep_values(&document.parameters, MOST_SWEPT) else {
        return Vec::new();
    };
    let root = Pointer::root().key("parameters");
    let refuses = |env: &Env| texts.iter().any(|text| compile(text.text, env).is_err());
    swept
        .iter()
        .filter(|parameter| {
            let values = parameter.values.iter();
            values
                .into_iter()
                .any(|value| refuses(&with_value(&env, &parameter.name, value)))
        })
        .map(|parameter| {
            let message = "a value of this sweep does not fit an expression that reads it";
            Issue::new(
                Code::ParamType,
                &root.key(&parameter.name).key("sweep"),
                message,
            )
        })
        .collect()
}

pub fn programs(document: &Document) -> Vec<Program> {
    let env = env_of(document);
    texts(document)
        .into_iter()
        .filter_map(|text| compile(text.text, &env).ok())
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/expressions.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/stock_chain_reads.rs"]
mod stock_chain_tests;
