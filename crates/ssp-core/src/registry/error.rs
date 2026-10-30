use time::Date;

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
    #[error("key id {id} where {expected} comes next")]
    IdOutOfOrder { id: u32, expected: u32 },
    #[error("the key {key} already has id {id}")]
    KeyRepeated { key: String, id: u32 },
    #[error("id {0} is not assigned")]
    UnassignedId(u32),
    #[error("{1} {0} is already registered")]
    DayRepeated(Date, String),
    #[error("the day record does not list id {0}, which its batch added")]
    DayMissesId(u32),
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
            Self::IdOutOfOrder { .. } => "id_out_of_order",
            Self::KeyRepeated { .. } => "key_repeated",
            Self::UnassignedId(_) => "unassigned_id",
            Self::DayRepeated(..) => "day_repeated",
            Self::DayMissesId(_) => "day_misses_id",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RegistryError {
    #[error("the registry folder {0} does not exist")]
    NoFolder(String),
    #[error("the registry is locked: {0} is held by another writer")]
    Locked(String),
    #[error("the registry is refused: the record at offset {offset} of {file} is bad: {error}")]
    Refused {
        file: String,
        offset: u64,
        error: BadRecord,
    },
    #[error("the batch is refused: {0}")]
    Batch(BadRecord),
    #[error("{0}")]
    Io(String),
    #[error("the registry takes no more appends: an earlier write or fsync failed")]
    Broken,
}

impl RegistryError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::NoFolder(_) => "no_folder",
            Self::Locked(_) => "locked",
            Self::Refused { .. } => "refused",
            Self::Batch(_) => "batch",
            Self::Io(_) => "io",
            Self::Broken => "broken",
        }
    }
}
