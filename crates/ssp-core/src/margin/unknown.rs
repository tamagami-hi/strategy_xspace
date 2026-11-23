use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unknown {
    NoFile { underlying: String },
    FileRefused { file: String, why: String },
    ContractMissing { contract: String, file: String },
    NoElm { contract: String },
    NotInSpan { symbol: String },
    NoPrice { trade: u32 },
    NoSession,
    TooLarge { underlying: String },
}

impl Unknown {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoFile { .. } => "no_file",
            Self::FileRefused { .. } => "file_refused",
            Self::ContractMissing { .. } => "contract_missing",
            Self::NoElm { .. } => "no_elm",
            Self::NotInSpan { .. } => "not_in_span",
            Self::NoPrice { .. } => "no_price",
            Self::NoSession => "no_session",
            Self::TooLarge { .. } => "too_large",
        }
    }
}

impl fmt::Display for Unknown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.code())?;
        match self {
            Self::NoFile { underlying } => {
                write!(formatter, ": no file was in force for {underlying}")
            }
            Self::FileRefused { file, why } => write!(formatter, ": {file}: {why}"),
            Self::ContractMissing { contract, file } => {
                write!(formatter, ": {contract} is not in {file}")
            }
            Self::NoElm { contract } => write!(formatter, ": {contract} has no ELM rate"),
            Self::NotInSpan { symbol } => write!(formatter, ": {symbol} is an equity"),
            Self::NoPrice { trade } => write!(formatter, ": trade {trade} has no exit price"),
            Self::NoSession => Ok(()),
            Self::TooLarge { underlying } => {
                write!(formatter, ": {underlying}'s margin is past what paise hold")
            }
        }
    }
}
