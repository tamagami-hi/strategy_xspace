use super::error::ExprError;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Token {
    Time(u32),
    Duration(u32),
    Number(String),
    Text(String),
    Bool(bool),
    Ident(String),
    And,
    Or,
    Not,
    CrossesAbove,
    CrossesBelow,
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Dot,
    Comma,
    Plus,
    Minus,
    Star,
    Slash,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Spanned {
    pub(super) token: Token,
    pub(super) offset: usize,
}

const SECONDS_PER_MINUTE: u32 = 60;
const SECONDS_PER_HOUR: u32 = 3_600;

struct Scanner {
    chars: Vec<char>,
    position: usize,
}

impl Scanner {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.position + ahead).copied()
    }

    fn digit_at(&self, ahead: usize) -> Option<u32> {
        self.peek(ahead).and_then(|found| found.to_digit(10))
    }

    fn two_digits_at(&self, ahead: usize) -> Option<u32> {
        Some(self.digit_at(ahead)? * 10 + self.digit_at(ahead + 1)?)
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> String {
        let start = self.position;
        while self.peek(0).is_some_and(&keep) {
            self.position += 1;
        }
        self.chars[start..self.position].iter().collect()
    }

    fn time(&mut self) -> Option<Result<Token, ExprError>> {
        let hours = self.two_digits_at(0)?;
        let minutes = self.two_digits_at(3)?;
        let seconds = self.two_digits_at(6)?;
        if self.peek(2) != Some(':') || self.peek(5) != Some(':') {
            return None;
        }
        if hours > 23 || minutes > 59 || seconds > 59 {
            let message = "expected a time from 00:00:00 to 23:59:59";
            return Some(Err(ExprError::parse(self.position, message)));
        }
        self.position += 8;
        Some(Ok(Token::Time(
            hours * SECONDS_PER_HOUR + minutes * SECONDS_PER_MINUTE + seconds,
        )))
    }

    fn duration(&mut self, digits: &str, unit: char, offset: usize) -> Result<Token, ExprError> {
        self.position += 1;
        let scale = match unit {
            'h' => SECONDS_PER_HOUR,
            'm' => SECONDS_PER_MINUTE,
            _ => 1,
        };
        digits
            .parse::<u32>()
            .ok()
            .and_then(|count| count.checked_mul(scale))
            .map(Token::Duration)
            .ok_or_else(|| ExprError::parse(offset, "expected a shorter duration"))
    }

    fn number(&mut self) -> Result<Token, ExprError> {
        let offset = self.position;
        let digits = self.take_while(|found| found.is_ascii_digit());
        match self.peek(0) {
            Some(unit @ ('s' | 'm' | 'h')) => self.duration(&digits, unit, offset),
            Some('.') if self.digit_at(1).is_some() => {
                self.position += 1;
                let fraction = self.take_while(|found| found.is_ascii_digit());
                Ok(Token::Number(format!("{digits}.{fraction}")))
            }
            _ => Ok(Token::Number(digits)),
        }
    }

    fn text(&mut self) -> Result<Token, ExprError> {
        let offset = self.position;
        self.position += 1;
        let mut text = String::new();
        loop {
            match self.peek(0) {
                None => return Err(ExprError::parse(offset, "expected a closing '\"'")),
                Some('"') => {
                    self.position += 1;
                    return Ok(Token::Text(text));
                }
                Some('\\') => {
                    let Some(escaped @ ('"' | '\\')) = self.peek(1) else {
                        let message = "expected '\\\"' or '\\\\' after a backslash";
                        return Err(ExprError::parse(self.position, message));
                    };
                    text.push(escaped);
                    self.position += 2;
                }
                Some(found) => {
                    text.push(found);
                    self.position += 1;
                }
            }
        }
    }

    fn word(&mut self) -> Token {
        let word = self.take_while(|found| {
            found == '_' || found.is_ascii_lowercase() || found.is_ascii_digit()
        });
        match word.as_str() {
            "and" => Token::And,
            "or" => Token::Or,
            "not" => Token::Not,
            "true" => Token::Bool(true),
            "false" => Token::Bool(false),
            "crosses_above" => Token::CrossesAbove,
            "crosses_below" => Token::CrossesBelow,
            _ => Token::Ident(word),
        }
    }

    fn symbol(&mut self, found: char) -> Result<Token, ExprError> {
        let pair = self.peek(1) == Some('=');
        let token = match (found, pair) {
            ('(', _) => Token::LeftParen,
            (')', _) => Token::RightParen,
            ('[', _) => Token::LeftBracket,
            (']', _) => Token::RightBracket,
            ('.', _) => Token::Dot,
            (',', _) => Token::Comma,
            ('+', _) => Token::Plus,
            ('-', _) => Token::Minus,
            ('*', _) => Token::Star,
            ('/', _) => Token::Slash,
            ('<', true) => Token::LessEqual,
            ('<', false) => Token::Less,
            ('>', true) => Token::GreaterEqual,
            ('>', false) => Token::Greater,
            ('=', true) => Token::Equal,
            ('!', true) => Token::NotEqual,
            _ => {
                let message = format!("expected a value or an operator, found '{found}'");
                return Err(ExprError::parse(self.position, message));
            }
        };
        self.position += if pair && "<>=!".contains(found) { 2 } else { 1 };
        Ok(token)
    }

    fn next(&mut self) -> Result<Token, ExprError> {
        let Some(found) = self.peek(0) else {
            return Ok(Token::End);
        };
        if found.is_ascii_digit() {
            return self.time().unwrap_or_else(|| self.number());
        }
        match found {
            '"' => self.text(),
            '_' | 'a'..='z' => Ok(self.word()),
            _ => self.symbol(found),
        }
    }
}

pub(super) fn tokenize(text: &str) -> Result<Vec<Spanned>, ExprError> {
    let mut scanner = Scanner {
        chars: text.chars().collect(),
        position: 0,
    };
    let mut tokens = Vec::new();
    loop {
        scanner.take_while(char::is_whitespace);
        let offset = scanner.position;
        let token = scanner.next()?;
        let finished = token == Token::End;
        tokens.push(Spanned { token, offset });
        if finished {
            return Ok(tokens);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/tokens.rs"]
mod tests;
