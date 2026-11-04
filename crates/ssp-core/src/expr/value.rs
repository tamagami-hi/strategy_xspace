use super::ast::{Arith, Comparison};
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Price,
    Number,
    Bool,
    Time,
    Duration,
    Text,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Unknown,
    Price(i64),
    Number(f64),
    Bool(bool),
    Time(u32),
    Duration(u32),
    Text(String),
}

impl Value {
    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Price(paise) => Some(*paise as f64),
            Self::Number(number) => Some(*number),
            _ => None,
        }
    }

    pub fn is_true(&self) -> bool {
        matches!(self, Self::Bool(true))
    }

    pub(super) fn from_number(number: Option<f64>) -> Self {
        number
            .filter(|known| known.is_finite())
            .map_or(Self::Unknown, Self::Number)
    }

    pub(super) fn from_price(paise: Option<i64>) -> Self {
        paise.map_or(Self::Unknown, Self::Price)
    }

    pub(super) fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown)
    }
}

pub(super) fn arithmetic(op: Arith, left: &Value, right: &Value) -> Value {
    if let (Value::Price(a), Value::Price(b)) = (left, right) {
        match op {
            Arith::Add => return Value::from_price(a.checked_add(*b)),
            Arith::Subtract => return Value::from_price(a.checked_sub(*b)),
            Arith::Multiply | Arith::Divide => {}
        }
    }
    let (Some(a), Some(b)) = (left.number(), right.number()) else {
        return Value::Unknown;
    };
    Value::from_number(Some(match op {
        Arith::Add => a + b,
        Arith::Subtract => a - b,
        Arith::Multiply => a * b,
        Arith::Divide => a / b,
    }))
}

pub(super) fn negate(value: &Value) -> Value {
    match value {
        Value::Price(paise) => Value::from_price(paise.checked_neg()),
        Value::Number(number) => Value::Number(-number),
        _ => Value::Unknown,
    }
}

fn ordering(left: &Value, right: &Value) -> Option<Ordering> {
    match (left, right) {
        (Value::Price(a), Value::Price(b)) => Some(a.cmp(b)),
        (Value::Time(a), Value::Time(b)) | (Value::Duration(a), Value::Duration(b)) => {
            Some(a.cmp(b))
        }
        (Value::Bool(a), Value::Bool(b)) => Some(a.cmp(b)),
        (Value::Text(a), Value::Text(b)) => Some(a.cmp(b)),
        _ => left.number()?.partial_cmp(&right.number()?),
    }
}

pub(super) fn compare(op: Comparison, left: &Value, right: &Value) -> Value {
    let Some(order) = ordering(left, right) else {
        return Value::Unknown;
    };
    Value::Bool(match op {
        Comparison::Less => order.is_lt(),
        Comparison::LessEqual => order.is_le(),
        Comparison::Greater => order.is_gt(),
        Comparison::GreaterEqual => order.is_ge(),
        Comparison::Equal => order.is_eq(),
        Comparison::NotEqual => order.is_ne(),
    })
}

pub(super) fn and(left: &Value, right: &Value) -> Value {
    match (left, right) {
        (Value::Bool(false), _) | (_, Value::Bool(false)) => Value::Bool(false),
        (Value::Bool(true), Value::Bool(true)) => Value::Bool(true),
        _ => Value::Unknown,
    }
}

pub(super) fn or(left: &Value, right: &Value) -> Value {
    match (left, right) {
        (Value::Bool(true), _) | (_, Value::Bool(true)) => Value::Bool(true),
        (Value::Bool(false), Value::Bool(false)) => Value::Bool(false),
        _ => Value::Unknown,
    }
}

pub(super) fn not(value: &Value) -> Value {
    match value {
        Value::Bool(known) => Value::Bool(!known),
        _ => Value::Unknown,
    }
}
