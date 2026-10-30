use super::document::{Parameter, Sweep};
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::Reader;
use super::values::{ParamValue, ParamValues};
use std::collections::BTreeMap;

pub fn parameters(
    reader: &mut Reader,
    json: &Json,
    path: &Pointer,
) -> Option<BTreeMap<String, Parameter>> {
    let Json::Object(members) = json else {
        let message = format!("expected an object, found {}", json.kind());
        reader.error(Code::Type, path, message);
        return None;
    };
    let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    let fields = reader.object(json, path, &names, &[])?;
    let mut parameters = BTreeMap::new();
    let mut whole = true;
    for name in names {
        let at = fields.at(name);
        let found = fields
            .find(name)
            .and_then(|value| parameter(reader, value, &at));
        match found {
            Some(parameter) => {
                parameters.insert(name.to_string(), parameter);
            }
            None => whole = false,
        }
    }
    whole.then_some(parameters)
}

fn parameter(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Parameter> {
    let fields = reader.object(json, path, &["value", "sweep"], &[])?;
    let value = reader.required(&fields, "value");
    let value = value.and_then(|value| param_value(reader, value, &fields.at("value")));
    let sweep = match fields.find("sweep") {
        None | Some(Json::Null) => Some(None),
        Some(found) => sweep(reader, found, &fields.at("sweep")).map(Some),
    };
    Some(Parameter {
        value: value?,
        sweep: sweep?,
    })
}

fn param_value(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamValue> {
    match json {
        Json::Number(text) => Some(ParamValue::Number(text.clone())),
        Json::String(text) => Some(ParamValue::Text(text.clone())),
        other => {
            let message = format!("expected a number or a string, found {}", other.kind());
            reader.error(Code::Type, path, message);
            None
        }
    }
}

fn sweep(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Sweep> {
    let fields = reader.object(json, path, &["values", "from", "to", "step"], &[])?;
    if let Some(values) = fields.find("values") {
        if ["from", "to", "step"]
            .iter()
            .any(|key| fields.find(key).is_some())
        {
            reader.error(
                Code::Sweep,
                path,
                "a sweep is either values or from, to and step",
            );
            return None;
        }
        let items = reader.list(values, &fields.at("values"))?;
        let read: Option<Vec<ParamValue>> = items
            .iter()
            .enumerate()
            .map(|(index, item)| param_value(reader, item, &fields.at("values").index(index)))
            .collect();
        return Some(Sweep::Values { values: read? });
    }
    let mut bound = |key: &str| {
        let value = reader.required(&fields, key)?;
        param_value(reader, value, &fields.at(key))
    };
    let (from, to, step) = (bound("from"), bound("to"), bound("step"));
    Some(Sweep::Range {
        from: from?,
        to: to?,
        step: step?,
    })
}

pub fn defaults(parameters: &BTreeMap<String, Parameter>) -> ParamValues {
    parameters
        .iter()
        .map(|(name, parameter)| (name.clone(), parameter.value.clone()))
        .collect()
}
