use super::decimal::{DecimalError, percent_ppb, ratio_ppb, span_seconds, time_of_day, whole};
use super::issue::{Code, Issue, Pointer};
use super::json::Json;
use super::values::{Clock, ParamOr, Percent, Ratio, Span};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseKind {
    Percent,
    Ratio,
    Integer { min: i64, max: i64 },
    Clock,
    Span,
}

impl UseKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Percent => "a percentage",
            Self::Ratio => "a plain number",
            Self::Integer { .. } => "a whole number",
            Self::Clock => "a time of day",
            Self::Span => "a duration",
        }
    }

    pub fn same_type(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamUse {
    pub name: String,
    pub kind: UseKind,
    pub path: Pointer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Empty {
    Null,
    List,
    NoLazyLegs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unbuilt {
    pub key: &'static str,
    pub empty: Empty,
    pub milestone: &'static str,
}

pub const fn unbuilt(key: &'static str, empty: Empty, milestone: &'static str) -> Unbuilt {
    Unbuilt {
        key,
        empty,
        milestone,
    }
}

pub struct Fields<'a> {
    members: &'a [(String, Json)],
    path: Pointer,
}

impl<'a> Fields<'a> {
    pub fn at(&self, key: &str) -> Pointer {
        self.path.key(key)
    }

    pub fn find(&self, key: &str) -> Option<&'a Json> {
        self.members
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }
}

#[derive(Debug, Default)]
pub struct Reader {
    pub issues: Vec<Issue>,
    pub uses: Vec<ParamUse>,
}

impl Reader {
    pub fn error(&mut self, code: Code, path: &Pointer, message: impl Into<String>) {
        self.issues.push(Issue::new(code, path, message));
    }

    fn mistyped(&mut self, path: &Pointer, expected: &str, found: &Json) {
        let message = format!("expected {expected}, found {}", found.kind());
        self.error(Code::Type, path, message);
    }

    pub fn object<'a>(
        &mut self,
        json: &'a Json,
        path: &Pointer,
        keys: &[&str],
        unbuilt: &[Unbuilt],
    ) -> Option<Fields<'a>> {
        let Json::Object(members) = json else {
            self.mistyped(path, "an object", json);
            return None;
        };
        let mut seen = BTreeSet::new();
        for (key, value) in members {
            let at = path.key(key);
            if !seen.insert(key.as_str()) {
                self.error(Code::Type, &at, format!("{key} is named twice"));
            } else if let Some(later) = unbuilt.iter().find(|entry| entry.key == key) {
                self.check_unbuilt(value, &at, *later);
            } else if !keys.contains(&key.as_str()) {
                self.error(
                    Code::UnknownField,
                    &at,
                    format!("{key} is not a field here"),
                );
            }
        }
        Some(Fields {
            members,
            path: path.clone(),
        })
    }

    fn check_unbuilt(&mut self, value: &Json, path: &Pointer, entry: Unbuilt) {
        let empty = match (entry.empty, value) {
            (_, Json::Null) => true,
            (Empty::List, Json::Array(items)) => items.is_empty(),
            (Empty::NoLazyLegs, Json::Object(members)) => members.iter().all(|(key, value)| {
                key == "open_lazy" && matches!(value, Json::Array(items) if items.is_empty())
            }),
            _ => false,
        };
        if !empty {
            let message = format!(
                "{} is built in {}; leave it empty",
                entry.key, entry.milestone
            );
            self.error(Code::Type, path, message);
        }
    }

    pub fn required<'a>(&mut self, fields: &Fields<'a>, key: &str) -> Option<&'a Json> {
        let found = fields.find(key);
        if found.is_none() {
            self.error(Code::Type, &fields.at(key), format!("{key} is required"));
        }
        found
    }

    pub fn field<'a, T>(
        &mut self,
        fields: &Fields<'a>,
        key: &str,
        read: impl FnOnce(&mut Self, &'a Json, &Pointer) -> Option<T>,
    ) -> Option<T> {
        let value = self.required(fields, key)?;
        read(self, value, &fields.at(key))
    }

    pub fn nullable<'a>(&mut self, fields: &Fields<'a>, key: &str) -> Option<Option<&'a Json>> {
        match self.required(fields, key)? {
            Json::Null => Some(None),
            value => Some(Some(value)),
        }
    }

    pub fn optional<'a, T>(
        &mut self,
        fields: &Fields<'a>,
        key: &str,
        read: impl FnOnce(&mut Self, &'a Json, &Pointer) -> Option<T>,
    ) -> Option<Option<T>> {
        match fields.find(key) {
            None | Some(Json::Null) => Some(None),
            Some(value) => read(self, value, &fields.at(key)).map(Some),
        }
    }

    pub fn tag<'a>(&mut self, json: &'a Json, path: &Pointer) -> Option<&'a str> {
        let Json::Object(members) = json else {
            self.mistyped(path, "an object", json);
            return None;
        };
        match members.iter().find(|(key, _)| key == "type") {
            Some((_, Json::String(tag))) => Some(tag.as_str()),
            Some((_, other)) => {
                self.mistyped(&path.key("type"), "a string", other);
                None
            }
            None => {
                self.error(Code::Type, &path.key("type"), "type is required");
                None
            }
        }
    }

    pub fn unknown_tag(
        &mut self,
        path: &Pointer,
        tag: &str,
        built: &[&str],
        later: &[(&str, &str)],
    ) {
        let at = path.key("type");
        match later.iter().find(|(name, _)| *name == tag) {
            Some((_, milestone)) => {
                let message = format!("{tag} is built in {milestone}");
                self.error(Code::Type, &at, message);
            }
            None => {
                let message = format!("{tag} is not one of {}", built.join(", "));
                self.error(Code::Type, &at, message);
            }
        }
    }

    pub fn string(&mut self, json: &Json, path: &Pointer) -> Option<String> {
        match json {
            Json::String(text) => Some(text.clone()),
            other => {
                self.mistyped(path, "a string", other);
                None
            }
        }
    }

    pub fn boolean(&mut self, json: &Json, path: &Pointer) -> Option<bool> {
        match json {
            Json::Bool(value) => Some(*value),
            other => {
                self.mistyped(path, "true or false", other);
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
        let text = self.string(json, path)?;
        let found = options.iter().find(|(name, _)| *name == text);
        if found.is_none() {
            let names: Vec<&str> = options.iter().map(|(name, _)| *name).collect();
            let message = format!("{text} is not one of {}", names.join(", "));
            self.error(Code::Type, path, message);
        }
        found.map(|(_, value)| *value)
    }

    pub fn list<'a>(&mut self, json: &'a Json, path: &Pointer) -> Option<&'a [Json]> {
        match json {
            Json::Array(items) => Some(items),
            other => {
                self.mistyped(path, "a list", other);
                None
            }
        }
    }

    pub fn integer(&mut self, json: &Json, path: &Pointer, min: i64, max: i64) -> Option<i64> {
        let Json::Number(text) = json else {
            self.mistyped(path, "a whole number", json);
            return None;
        };
        let value = whole(text).ok().filter(|value| (min..=max).contains(value));
        if value.is_none() {
            let message = format!("{text} is not a whole number from {min} to {max}");
            self.error(Code::Type, path, message);
        }
        value
    }

    fn decimal(
        &mut self,
        json: &Json,
        path: &Pointer,
        expected: &str,
        too_many: &str,
        read: fn(&str) -> Result<i64, DecimalError>,
    ) -> Option<i64> {
        let Json::Number(text) = json else {
            self.mistyped(path, expected, json);
            return None;
        };
        match read(text) {
            Ok(ppb) => Some(ppb),
            Err(error) => {
                let why = match error {
                    DecimalError::TooManyPlaces => too_many,
                    DecimalError::NotDecimal => "is not a plain decimal",
                    DecimalError::TooLarge => "is too large",
                };
                self.error(Code::Type, path, format!("{text} {why}"));
                None
            }
        }
    }

    pub fn percent(&mut self, json: &Json, path: &Pointer) -> Option<Percent> {
        let too_many = "has more than 7 decimal places";
        self.decimal(json, path, "a percentage", too_many, percent_ppb)
            .map(Percent)
    }

    pub fn ratio(&mut self, json: &Json, path: &Pointer) -> Option<Ratio> {
        let too_many = "has more than 9 decimal places";
        let read = self.decimal(json, path, "a plain number", too_many, ratio_ppb);
        if read.is_some_and(|ppb| ppb < 0) {
            self.error(Code::Type, path, "the number is not negative");
            return None;
        }
        read.map(Ratio)
    }

    pub fn clock(&mut self, json: &Json, path: &Pointer) -> Option<Clock> {
        let text = self.string(json, path)?;
        let time = time_of_day(&text);
        if time.is_none() {
            self.error(Code::Type, path, format!("{text} is not a time HH:MM:SS"));
        }
        time.map(Clock)
    }

    pub fn span(&mut self, json: &Json, path: &Pointer) -> Option<Span> {
        let text = self.string(json, path)?;
        let seconds = span_seconds(&text);
        if seconds.is_none() {
            let message = format!("{text} is not a duration such as 90s, 5m or 2h");
            self.error(Code::Type, path, message);
        }
        seconds.map(Span)
    }

    pub fn param_or<T>(
        &mut self,
        json: &Json,
        path: &Pointer,
        kind: UseKind,
        literal: impl FnOnce(&mut Self, &Json, &Pointer) -> Option<T>,
    ) -> Option<ParamOr<T>> {
        let Json::Object(members) = json else {
            return literal(self, json, path).map(ParamOr::Literal);
        };
        let fields = self.object(json, path, &["param"], &[])?;
        let value = self.required(&fields, "param")?;
        let name = self.string(value, &fields.at("param"))?;
        if members.len() != 1 {
            return None;
        }
        self.uses.push(ParamUse {
            name: name.clone(),
            kind,
            path: path.clone(),
        });
        Some(ParamOr::Param(name))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read.rs"]
mod tests;
