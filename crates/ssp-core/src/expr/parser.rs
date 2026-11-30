use super::ast::{Arith, Comparison, Direction, Expr, Kind, Logic};
use super::error::ExprError;
use super::tokens::{Spanned, Token, tokenize};

pub(super) const MAX_NESTING: usize = 64;
pub(super) const MAX_TOKENS: usize = 1024;
pub(super) const MAX_SAMPLES: usize = 1_000_000;

type Parsed = Result<Expr, ExprError>;

struct Parser {
    chars: Vec<char>,
    tokens: Vec<Spanned>,
    position: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.position].token
    }

    fn offset(&self) -> usize {
        self.tokens[self.position].offset
    }

    fn end(&self) -> usize {
        let mut end = self.offset();
        while end > 0 && self.chars[end - 1].is_whitespace() {
            end -= 1;
        }
        end
    }

    fn node(&self, offset: usize, kind: Kind) -> Expr {
        Expr {
            offset,
            end: self.end(),
            kind,
        }
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if token != Token::End {
            self.position += 1;
        }
        token
    }

    fn eat(&mut self, token: &Token) -> bool {
        let found = self.peek() == token;
        if found {
            self.advance();
        }
        found
    }

    fn found(&self) -> String {
        if *self.peek() == Token::End {
            return "the end of the expression".into();
        }
        let end = self.tokens[self.position + 1].offset;
        let text: String = self.chars[self.offset()..end].iter().collect();
        format!("'{}'", text.trim_end())
    }

    fn expected(&self, what: &str) -> ExprError {
        let message = format!("expected {what}, found {}", self.found());
        ExprError::parse(self.offset(), message)
    }

    fn expect(&mut self, token: &Token, what: &str) -> Result<(), ExprError> {
        if self.eat(token) {
            Ok(())
        } else {
            Err(self.expected(what))
        }
    }

    fn enter(&mut self) -> Result<(), ExprError> {
        if self.depth == MAX_NESTING {
            let message = format!("expected at most {MAX_NESTING} levels of nesting");
            return Err(ExprError::parse(self.offset(), message));
        }
        self.depth += 1;
        Ok(())
    }

    fn logic(&mut self, op: Logic, token: Token, next: fn(&mut Self) -> Parsed) -> Parsed {
        let start = self.offset();
        let mut left = next(self)?;
        while self.eat(&token) {
            let right = next(self)?;
            left = self.node(start, Kind::Logic(op, Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    fn or(&mut self) -> Parsed {
        self.logic(Logic::Or, Token::Or, Self::and)
    }

    fn and(&mut self) -> Parsed {
        self.logic(Logic::And, Token::And, Self::not)
    }

    fn not(&mut self) -> Parsed {
        if *self.peek() != Token::Not {
            return self.comparison();
        }
        let start = self.offset();
        self.enter()?;
        self.advance();
        let inner = self.not()?;
        self.depth -= 1;
        Ok(self.node(start, Kind::Not(Box::new(inner))))
    }

    fn comparison(&mut self) -> Parsed {
        let start = self.offset();
        let left = Box::new(self.sum()?);
        let build: fn(Box<Expr>, Box<Expr>) -> Kind = match self.peek() {
            Token::Less => |a, b| Kind::Compare(Comparison::Less, a, b),
            Token::LessEqual => |a, b| Kind::Compare(Comparison::LessEqual, a, b),
            Token::Greater => |a, b| Kind::Compare(Comparison::Greater, a, b),
            Token::GreaterEqual => |a, b| Kind::Compare(Comparison::GreaterEqual, a, b),
            Token::Equal => |a, b| Kind::Compare(Comparison::Equal, a, b),
            Token::NotEqual => |a, b| Kind::Compare(Comparison::NotEqual, a, b),
            Token::CrossesAbove => |a, b| Kind::Crosses(Direction::Above, a, b),
            Token::CrossesBelow => |a, b| Kind::Crosses(Direction::Below, a, b),
            _ => return Ok(*left),
        };
        self.advance();
        let right = Box::new(self.sum()?);
        Ok(self.node(start, build(left, right)))
    }

    fn arithmetic(
        &mut self,
        next: fn(&mut Self) -> Parsed,
        operator: fn(&Token) -> Option<Arith>,
    ) -> Parsed {
        let start = self.offset();
        let mut left = next(self)?;
        while let Some(op) = operator(self.peek()) {
            self.advance();
            let right = next(self)?;
            left = self.node(start, Kind::Arith(op, Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    fn sum(&mut self) -> Parsed {
        self.arithmetic(Self::term, |token| match token {
            Token::Plus => Some(Arith::Add),
            Token::Minus => Some(Arith::Subtract),
            _ => None,
        })
    }

    fn term(&mut self) -> Parsed {
        self.arithmetic(Self::unary, |token| match token {
            Token::Star => Some(Arith::Multiply),
            Token::Slash => Some(Arith::Divide),
            _ => None,
        })
    }

    fn unary(&mut self) -> Parsed {
        if *self.peek() != Token::Minus {
            return self.postfix();
        }
        let start = self.offset();
        self.enter()?;
        self.advance();
        let inner = self.unary()?;
        self.depth -= 1;
        Ok(self.node(start, Kind::Negate(Box::new(inner))))
    }

    fn samples(&mut self) -> Result<usize, ExprError> {
        let what = "a whole number of samples";
        let count = match self.peek() {
            Token::Number(text) => text.parse().ok().filter(|count| *count <= MAX_SAMPLES),
            _ => None,
        };
        let count = count.ok_or_else(|| self.expected(what))?;
        self.advance();
        Ok(count)
    }

    fn postfix(&mut self) -> Parsed {
        let start = self.offset();
        let mut base = self.atom()?;
        loop {
            if self.eat(&Token::LeftBracket) {
                let samples = self.samples()?;
                self.expect(&Token::RightBracket, "']'")?;
                base = self.node(start, Kind::Index(Box::new(base), samples));
            } else if self.eat(&Token::Dot) {
                let Token::Ident(field) = self.peek().clone() else {
                    return Err(self.expected("a field name"));
                };
                self.advance();
                base = self.node(start, Kind::Field(Box::new(base), field));
            } else {
                return Ok(base);
            }
        }
    }

    fn arguments(&mut self) -> Result<Vec<Expr>, ExprError> {
        let mut arguments = Vec::new();
        if self.eat(&Token::RightParen) {
            return Ok(arguments);
        }
        loop {
            arguments.push(self.or()?);
            if self.eat(&Token::RightParen) {
                return Ok(arguments);
            }
            self.expect(&Token::Comma, "',' or ')'")?;
        }
    }

    fn name(&mut self, start: usize, name: String) -> Parsed {
        if *self.peek() != Token::LeftParen {
            return Ok(self.node(start, Kind::Name(name)));
        }
        self.enter()?;
        self.advance();
        let arguments = self.arguments()?;
        self.depth -= 1;
        Ok(self.node(start, Kind::Call(name, arguments)))
    }

    fn parenthesised(&mut self) -> Parsed {
        self.enter()?;
        self.advance();
        let inner = self.or()?;
        self.expect(&Token::RightParen, "')'")?;
        self.depth -= 1;
        Ok(inner)
    }

    fn atom(&mut self) -> Parsed {
        let start = self.offset();
        if *self.peek() == Token::LeftParen {
            return self.parenthesised();
        }
        let kind = match self.peek().clone() {
            Token::Number(text) => Kind::Number(text),
            Token::Time(seconds) => Kind::Time(seconds),
            Token::Duration(seconds) => Kind::Duration(seconds),
            Token::Text(text) => Kind::Text(text),
            Token::Bool(known) => Kind::Bool(known),
            Token::Ident(name) => {
                self.advance();
                return self.name(start, name);
            }
            _ => return Err(self.expected("a value")),
        };
        self.advance();
        Ok(self.node(start, kind))
    }
}

pub(super) fn parse(text: &str) -> Parsed {
    let tokens = tokenize(text)?;
    if let Some(past) = tokens.get(MAX_TOKENS) {
        let message = format!("expected at most {MAX_TOKENS} tokens");
        return Err(ExprError::parse(past.offset, message));
    }
    let mut parser = Parser {
        chars: text.chars().collect(),
        tokens,
        position: 0,
        depth: 0,
    };
    let expr = parser.or()?;
    if *parser.peek() != Token::End {
        return Err(parser.expected("the end of the expression"));
    }
    Ok(expr)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/parser.rs"]
mod tests;
