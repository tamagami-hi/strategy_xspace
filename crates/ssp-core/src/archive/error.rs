#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameRefusal {
    ShortPayload,
    VectorLengthMismatch,
    TrailingBytes,
    AxisEmpty,
    AxisTooWide,
    AxisNotPositive,
    AxisNotAscending,
    HeaderAxisMismatch,
    DepthLevels,
    OffDate,
    UnknownTag,
    UnexpectedHeader,
}

impl FrameRefusal {
    pub fn name(self) -> &'static str {
        match self {
            Self::ShortPayload => "short_payload",
            Self::VectorLengthMismatch => "vector_length_mismatch",
            Self::TrailingBytes => "trailing_bytes",
            Self::AxisEmpty => "axis_empty",
            Self::AxisTooWide => "axis_too_wide",
            Self::AxisNotPositive => "axis_not_positive",
            Self::AxisNotAscending => "axis_not_ascending",
            Self::HeaderAxisMismatch => "header_axis_mismatch",
            Self::DepthLevels => "depth_levels",
            Self::OffDate => "off_date",
            Self::UnknownTag => "unknown_tag",
            Self::UnexpectedHeader => "unexpected_header",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    #[error("the file could not be read: {0}")]
    Read(String),
    #[error("the file could not be read: {0}")]
    Disk(String),
    #[error("the file could not be read: {0}")]
    CutOff(String),
    #[error("the file has no header record")]
    NoHeader,
    #[error("the header names schema {0}, which the reader does not know")]
    UnknownSchema(u32),
    #[error("the header's {0} is malformed")]
    BadHeader(&'static str),
    #[error("the header's strike axis is refused: {}", .0.name())]
    BadHeaderAxis(FrameRefusal),
    #[error("the header's {field} is {found}, the path says {expected}")]
    HeaderMismatch {
        field: &'static str,
        found: String,
        expected: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DayError {
    #[error("no {underlying} file for {date}")]
    Missing {
        underlying: String,
        date: time::Date,
    },
    #[error("the folder could not be listed: {0}")]
    Listing(String),
    #[error("{file} is refused: {error}")]
    FileRefused { file: String, error: FileError },
    #[error("the segments' headers disagree: {0}")]
    SegmentsDisagree(String),
}

impl DayError {
    pub fn is_on_disk(&self) -> bool {
        matches!(
            self,
            Self::FileRefused {
                error: FileError::Disk(_),
                ..
            }
        )
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Missing { .. } => "missing",
            Self::Listing(_) => "listing",
            Self::FileRefused { .. } => "file_refused",
            Self::SegmentsDisagree(_) => "segments_disagree",
        }
    }
}

impl FileError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Read(_) | Self::Disk(_) | Self::CutOff(_) => "read",
            Self::NoHeader => "no_header",
            Self::UnknownSchema(_) => "unknown_schema",
            Self::BadHeader(_) => "bad_header",
            Self::BadHeaderAxis(_) => "bad_header_axis",
            Self::HeaderMismatch { .. } => "header_mismatch",
        }
    }
}
