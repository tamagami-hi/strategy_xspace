pub const E_EXPR_PARSE: &str = "E_EXPR_PARSE";
pub const E_EXPR_TYPE: &str = "E_EXPR_TYPE";
pub const E_INDICATOR_INPUT: &str = "E_INDICATOR_INPUT";
pub const E_SERIES_FOR_MODE: &str = "E_SERIES_FOR_MODE";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprError {
    pub code: &'static str,
    pub offset: usize,
    pub message: String,
}

impl ExprError {
    pub(super) fn parse(offset: usize, message: impl Into<String>) -> Self {
        Self {
            code: E_EXPR_PARSE,
            offset,
            message: message.into(),
        }
    }

    pub(super) fn of_type(offset: usize, message: impl Into<String>) -> Self {
        Self {
            code: E_EXPR_TYPE,
            offset,
            message: message.into(),
        }
    }

    pub(super) fn indicator_input(offset: usize, message: impl Into<String>) -> Self {
        Self {
            code: E_INDICATOR_INPUT,
            offset,
            message: message.into(),
        }
    }

    pub(super) fn for_mode(offset: usize, message: impl Into<String>) -> Self {
        Self {
            code: E_SERIES_FOR_MODE,
            offset,
            message: message.into(),
        }
    }
}
