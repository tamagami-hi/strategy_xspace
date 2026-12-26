use super::table::SCHEMA_KEY;
use super::{ResultsError, SSP_SCHEMA};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fs;
use std::path::Path;

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), ResultsError> {
    let Value::Object(mut object) = serde_json::to_value(value)? else {
        return Err(ResultsError::NotAnObject);
    };
    object.insert(SCHEMA_KEY.to_string(), Value::from(SSP_SCHEMA));
    let mut bytes = serde_json::to_vec_pretty(&Value::Object(object))?;
    bytes.push(b'\n');
    fs::write(path, bytes)?;
    Ok(())
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, ResultsError> {
    parse_json(&fs::read(path)?)
}

pub fn parse_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, ResultsError> {
    let Value::Object(mut object) = serde_json::from_slice(bytes)? else {
        return Err(ResultsError::NotAnObject);
    };
    match object.remove(SCHEMA_KEY) {
        None => Err(ResultsError::NoSchema),
        Some(version) if version != SSP_SCHEMA => Err(ResultsError::UnknownSchema {
            found: version.to_string(),
            expected: SSP_SCHEMA,
        }),
        Some(_) => Ok(serde_json::from_value(Value::Object(object))?),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/json.rs"]
mod tests;
