use super::decimal::{percent_ppb, ratio_ppb, span_seconds, time_of_day, whole};
use super::document::{Parameter, Sweep};
use super::issue::{Code, Pointer};
use super::read::{Reader, UseKind};
use super::values::{Clock, ParamValue, Percent, Ratio, Span};
use std::collections::BTreeMap;

pub fn percent_of(value: &ParamValue) -> Option<Percent> {
    match value {
        ParamValue::Number(text) => percent_ppb(text).ok().map(Percent),
        ParamValue::Text(_) => None,
    }
}

pub fn ratio_of(value: &ParamValue) -> Option<Ratio> {
    match value {
        ParamValue::Number(text) => ratio_ppb(text).ok().filter(|ppb| *ppb >= 0).map(Ratio),
        ParamValue::Text(_) => None,
    }
}

pub fn integer_of(value: &ParamValue, min: i64, max: i64) -> Option<i64> {
    match value {
        ParamValue::Number(text) => whole(text).ok().filter(|value| (min..=max).contains(value)),
        ParamValue::Text(_) => None,
    }
}

pub fn clock_of(value: &ParamValue) -> Option<Clock> {
    match value {
        ParamValue::Text(text) => time_of_day(text).map(Clock),
        ParamValue::Number(_) => None,
    }
}

pub fn span_of(value: &ParamValue) -> Option<Span> {
    match value {
        ParamValue::Text(text) => span_seconds(text).map(Span),
        ParamValue::Number(_) => None,
    }
}

pub fn fits(kind: UseKind, value: &ParamValue) -> bool {
    match kind {
        UseKind::Percent => percent_of(value).is_some(),
        UseKind::Ratio => ratio_of(value).is_some(),
        UseKind::Integer { min, max } => integer_of(value, min, max).is_some(),
        UseKind::Clock => clock_of(value).is_some(),
        UseKind::Span => span_of(value).is_some(),
        UseKind::Choice => matches!(value, ParamValue::Text(_)),
    }
}

pub fn check_params(reader: &mut Reader, parameters: &BTreeMap<String, Parameter>) {
    let uses = reader.uses.clone();
    for used in &uses {
        if !parameters.contains_key(&used.name) {
            let message = format!("{} is not a declared parameter", used.name);
            reader.error(Code::ParamUnknown, &used.path, message);
        }
    }
    let root = Pointer::root().key("parameters");
    for (name, parameter) in parameters {
        let at = root.key(name);
        let kinds: Vec<UseKind> = uses
            .iter()
            .filter(|used| used.name == *name)
            .map(|used| used.kind)
            .collect();
        if let Some(first) = kinds.first()
            && kinds.iter().any(|kind| !kind.same_type(*first))
        {
            let message = format!("{name} is used as two types");
            reader.error(Code::ParamType, &at, message);
            continue;
        }
        check_values(reader, &at, parameter, &kinds);
        check_choices(reader, &at, name, parameter);
        if let Some(sweep) = &parameter.sweep {
            check_sweep(reader, &at.key("sweep"), sweep, kinds.first().copied());
        }
    }
}

fn check_values(reader: &mut Reader, at: &Pointer, parameter: &Parameter, kinds: &[UseKind]) {
    let mut values = vec![(at.key("value"), &parameter.value)];
    if let Some(Sweep::Values { values: swept }) = &parameter.sweep {
        let path = at.key("sweep").key("values");
        values.extend(
            swept
                .iter()
                .enumerate()
                .map(|(index, value)| (path.index(index), value)),
        );
    }
    for (path, value) in &values {
        if let Some(kind) = kinds.iter().find(|kind| !fits(**kind, value)) {
            let message = format!("the value does not fit its use as {}", kind.name());
            reader.error(Code::ParamType, path, message);
        }
    }
}

fn check_choices(reader: &mut Reader, at: &Pointer, name: &str, parameter: &Parameter) {
    let Some(Sweep::Values { values }) = &parameter.sweep else {
        return;
    };
    let listed = |options: &[String], value: &ParamValue| matches!(value, ParamValue::Text(text) if options.contains(text));
    let path = at.key("sweep").key("values");
    let refused: Vec<usize> = reader
        .choices
        .iter()
        .filter(|used| used.name == name)
        .flat_map(|used| {
            let values = values.iter().enumerate();
            values
                .filter(|(_, value)| !listed(&used.options, value))
                .map(|(index, _)| index)
        })
        .collect();
    for index in refused {
        let message = "the value is not one of the field's values";
        reader.error(Code::ParamType, &path.index(index), message);
    }
}

fn check_sweep(reader: &mut Reader, at: &Pointer, sweep: &Sweep, kind: Option<UseKind>) {
    match sweep {
        Sweep::Values { values } if values.is_empty() => {
            reader.error(
                Code::Sweep,
                &at.key("values"),
                "a sweep's values are not empty",
            );
        }
        Sweep::Values { .. } => {}
        Sweep::Range { from, to, step } => {
            let scaled = |value: &ParamValue| match kind {
                Some(UseKind::Integer { .. }) => integer_of(value, i64::MIN, i64::MAX),
                Some(UseKind::Clock | UseKind::Span | UseKind::Choice) => None,
                Some(UseKind::Ratio) => ratio_of(value).map(|ratio| ratio.0),
                Some(UseKind::Percent) | None => percent_of(value).map(|percent| percent.0),
            };
            let bounds = [("from", from), ("to", to), ("step", step)].map(|(key, value)| {
                let found = scaled(value);
                if found.is_none() {
                    let expected = kind.map_or("a number", UseKind::name);
                    reader.error(
                        Code::ParamType,
                        &at.key(key),
                        format!("expected {expected}"),
                    );
                }
                found
            });
            let [Some(from), Some(to), Some(step)] = bounds else {
                return;
            };
            if from > to {
                reader.error(Code::Sweep, at, "from is greater than to");
            }
            if step <= 0 {
                reader.error(Code::Sweep, &at.key("step"), "step is not above 0");
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/params.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/enum_params.rs"]
mod enum_tests;
