use super::market::{FutureSlot, OptionRef};
use super::value::ValueType;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Anchor {
    Spot,
    Vix,
    AtmStraddle,
    Straddle(i64),
    Option(OptionRef),
    OptionIv(OptionRef),
    AtmIv,
    Future(FutureSlot),
    Leg(String),
    Mtm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
    CrossesAbove,
    CrossesBelow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperandClock {
    Constant,
    Scalar,
    Second,
    Bars(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rung {
    pub slot: usize,
    pub text: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Operand {
    pub slot: usize,
    pub text: String,
    pub ty: ValueType,
    pub clock: OperandClock,
    pub anchor: Option<Anchor>,
    pub is_anchor_read: bool,
    pub rungs: Vec<Rung>,
    pub rung_scale: f64,
}

impl Operand {
    pub fn is_numeric(&self) -> bool {
        matches!(self.ty, ValueType::Price | ValueType::Number)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Above {
    And(usize),
    Or(usize),
    Not,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Compared {
    pub relation: Relation,
    pub slot: usize,
    pub text: String,
    pub left: Operand,
    pub right: Operand,
    pub above: Vec<Above>,
}

impl Compared {
    pub fn anchor(&self) -> Option<&Anchor> {
        let constant = |operand: &Operand| operand.clock == OperandClock::Constant;
        match (&self.left.anchor, &self.right.anchor) {
            (Some(left), Some(right)) if left == right => Some(left),
            (Some(left), None) if constant(&self.right) => Some(left),
            (None, Some(right)) if constant(&self.left) => Some(right),
            _ => None,
        }
    }

    pub fn is_drawn(&self) -> bool {
        let both_constant =
            self.left.clock == OperandClock::Constant && self.right.clock == OperandClock::Constant;
        self.left.is_numeric() && self.right.is_numeric() && !both_constant
    }
}
