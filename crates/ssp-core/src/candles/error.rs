use std::io;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CandleFileError {
    #[error("the file could not be read: {0}")]
    Read(String),
    #[error("the zstd stream is refused: {0}")]
    Zstd(String),
    #[error("the file holds no header record")]
    Empty,
    #[error("the first record's tag is {0}, not a header's")]
    FirstTag(u32),
    #[error("the {schema} file names schema version {version}, which the reader does not know")]
    UnknownVersion { schema: &'static str, version: u32 },
    #[error("the file names schema {found:?} where a {expected} file belongs")]
    OtherSchema {
        found: String,
        expected: &'static str,
    },
    #[error("the header's {0} is malformed")]
    BadHeader(&'static str),
    #[error("the header's {field} is {found}, the path says {expected}")]
    HeaderMismatch {
        field: &'static str,
        found: String,
        expected: String,
    },
    #[error("the record at byte {offset} is torn")]
    TornTail { offset: u64 },
    #[error(
        "the header's spot_symbol is {found}, not {expected}: a stock's symbol is \
         <exchange>:<tradingsymbol>-EQ"
    )]
    NotATradingsymbol { found: String, expected: String },
}

impl CandleFileError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Read(_) => "read",
            Self::Zstd(_) => "zstd",
            Self::Empty => "empty",
            Self::FirstTag(_) => "first_tag",
            Self::UnknownVersion { .. } => "unknown_version",
            Self::OtherSchema { .. } => "other_schema",
            Self::BadHeader(_) => "bad_header",
            Self::HeaderMismatch { .. } => "header_mismatch",
            Self::TornTail { .. } => "torn_tail",
            Self::NotATradingsymbol { .. } => "not_a_tradingsymbol",
        }
    }

    pub(super) fn streaming(error: &io::Error) -> Self {
        match error.raw_os_error() {
            Some(_) => Self::Read(error.to_string()),
            None => Self::Zstd(error.to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CandleRefusal {
    ShortPayload,
    VectorLength,
    TrailingBytes,
    UnknownTag,
    SecondHeader,
    StampRepeated,
    StampDescending,
    OffDate,
    OffMinute,
    FlagOffValue,
    UnknownFlag,
    AxisEmpty,
    AxisTooWide,
    AxisNotPositive,
    AxisNotAscending,
    AxisChanged,
}

impl CandleRefusal {
    pub fn name(self) -> &'static str {
        match self {
            Self::ShortPayload => "short_payload",
            Self::VectorLength => "vector_length",
            Self::TrailingBytes => "trailing_bytes",
            Self::UnknownTag => "unknown_tag",
            Self::SecondHeader => "second_header",
            Self::StampRepeated => "stamp_repeated",
            Self::StampDescending => "stamp_descending",
            Self::OffDate => "off_date",
            Self::OffMinute => "off_minute",
            Self::FlagOffValue => "flag_off_value",
            Self::UnknownFlag => "unknown_flag",
            Self::AxisEmpty => "axis_empty",
            Self::AxisTooWide => "axis_too_wide",
            Self::AxisNotPositive => "axis_not_positive",
            Self::AxisNotAscending => "axis_not_ascending",
            Self::AxisChanged => "axis_changed",
        }
    }
}
