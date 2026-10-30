#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BadRecord {
    #[error("the file does not begin with SSPREG")]
    Magic,
    #[error("the header names format version {0}, not 1")]
    FormatVersion(u16),
    #[error("the record's length {0} is outside 1 to 1048576")]
    Length(u32),
    #[error("the record's CRC is {stored:08x}, its bytes give {computed:08x}")]
    Crc { stored: u32, computed: u32 },
    #[error("the record's kind {0} is none of 1, 2 or 3")]
    UnknownKind(u8),
    #[error("the record's {0} does not parse")]
    Field(&'static str),
    #[error("the key's parts do not fit its kind: {0}")]
    KeyParts(&'static str),
    #[error("the key {stored} is spelled {spelled} from its parts")]
    Spelling { stored: String, spelled: String },
    #[error("the day record's ids are not strictly ascending")]
    IdsNotAscending,
}

impl BadRecord {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Magic => "magic",
            Self::FormatVersion(_) => "format_version",
            Self::Length(_) => "length",
            Self::Crc { .. } => "crc",
            Self::UnknownKind(_) => "unknown_kind",
            Self::Field(_) => "field",
            Self::KeyParts(_) => "key_parts",
            Self::Spelling { .. } => "spelling",
            Self::IdsNotAscending => "ids_not_ascending",
        }
    }
}
