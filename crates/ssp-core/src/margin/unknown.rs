use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unknown {
    NoFile { underlying: String },
    FileRefused { file: String, why: String },
    Unreadable { file: String, why: String },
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
            Self::Unreadable { .. } => "unreadable",
            Self::ContractMissing { .. } => "contract_missing",
            Self::NoElm { .. } => "no_elm",
            Self::NotInSpan { .. } => "not_in_span",
            Self::NoPrice { .. } => "no_price",
            Self::NoSession => "no_session",
            Self::TooLarge { .. } => "too_large",
        }
    }

    pub fn words(&self) -> String {
        match self {
            Self::NoFile { underlying } => format!("no SPAN file was in force for {underlying}"),
            Self::FileRefused { file, why } => format!("{file}: {why}"),
            Self::Unreadable { file, why } => format!("{file} could not be read: {why}"),
            Self::ContractMissing { contract, file } => format!("{contract} is not in {file}"),
            Self::NoElm { contract } => format!("{contract} has no exposure margin rate"),
            Self::NotInSpan { symbol } => {
                format!("{symbol} is an equity, which SPAN does not margin")
            }
            Self::NoPrice { trade } => format!("trade {trade} has no exit price"),
            Self::NoSession => "the day has no session hours".to_string(),
            Self::TooLarge { underlying } => {
                format!("{underlying}'s margin is past what paise hold")
            }
        }
    }
}

impl fmt::Display for Unknown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code(), self.words())
    }
}
