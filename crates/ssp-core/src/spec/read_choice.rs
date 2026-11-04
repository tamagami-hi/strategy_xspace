use super::document::Parameter;
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::{ParamUse, Reader, UseKind};
use super::values::{ParamValue, ParamValues};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceUse {
    pub name: String,
    pub options: Vec<String>,
}

impl Reader {
    pub fn with_values(values: &ParamValues) -> Self {
        Self {
            values: values.clone(),
            ..Self::default()
        }
    }

    pub fn declare(&mut self, parameters: &BTreeMap<String, Parameter>) {
        for (name, parameter) in parameters {
            self.values
                .entry(name.clone())
                .or_insert_with(|| parameter.value.clone());
        }
    }

    pub fn chosen(&mut self, json: &Json, path: &Pointer, options: &[String]) -> Option<String> {
        if !matches!(json, Json::Object(_)) {
            return self.string(json, path);
        }
        let fields = self.object(json, path, &["param"], &[])?;
        let value = self.required(&fields, "param")?;
        let name = self.string(value, &fields.at("param"))?;
        self.uses.push(ParamUse {
            name: name.clone(),
            kind: UseKind::Choice,
            path: path.clone(),
        });
        self.choices.push(ChoiceUse {
            name: name.clone(),
            options: options.to_vec(),
        });
        match self.values.get(&name) {
            Some(ParamValue::Text(text)) if options.contains(text) => Some(text.clone()),
            Some(_) => {
                let message = format!("{name} is not one of this field's values");
                self.error(Code::ParamType, path, message);
                None
            }
            None => {
                let message = format!("{name} is not a declared parameter");
                self.error(Code::ParamUnknown, path, message);
                None
            }
        }
    }

    pub fn choice<T: Copy>(
        &mut self,
        json: &Json,
        path: &Pointer,
        options: &[(&str, T)],
    ) -> Option<T> {
        let names: Vec<String> = options.iter().map(|(name, _)| name.to_string()).collect();
        let text = self.chosen(json, path, &names)?;
        let found = options.iter().find(|(name, _)| *name == text);
        if found.is_none() {
            let names: Vec<&str> = options.iter().map(|(name, _)| *name).collect();
            let message = format!("{text} is not one of {}", names.join(", "));
            self.error(Code::Type, path, message);
        }
        found.map(|(_, value)| *value)
    }
}
