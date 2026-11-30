use super::{Checker, Scalar};
use crate::expr::ast::Expr;
use crate::expr::op::Op;

const FEWEST: usize = 2;
const MOST: usize = 8;

impl Checker<'_> {
    pub(super) fn first_known(&mut self, arguments: &[Expr], offset: usize) -> Option<Scalar> {
        if !(FEWEST..=MOST).contains(&arguments.len()) {
            let message = format!("first_known takes {FEWEST} to {MOST} arguments");
            return self.refuse_type(offset, message);
        }
        let checked: Vec<Option<Scalar>> = arguments
            .iter()
            .map(|argument| self.value(argument))
            .collect();
        let inputs: Vec<Scalar> = checked.into_iter().collect::<Option<_>>()?;
        let ty = inputs[0].ty;
        let stray = arguments
            .iter()
            .zip(&inputs)
            .find(|(_, input)| !input.is_numeric() || input.ty != ty);
        if let Some((argument, _)) = stray {
            let message = "first_known takes all prices or all numbers";
            return self.refuse_type(argument.offset, message);
        }
        let slots = inputs.iter().map(|input| input.slot).collect();
        let joined: Vec<&Scalar> = inputs.iter().collect();
        Some(self.derived(Op::FirstKnown(slots), ty, &joined))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/expr/check/first_known.rs"]
mod tests;
