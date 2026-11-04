#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("block dimensions are invalid")]
    Dimensions,
    #[error("block buffers need {required} bytes; byte limit {limit} is invalid or insufficient")]
    BufferLimit { required: usize, limit: usize },
    #[error("the security or second is outside this block")]
    Index,
    #[error("block lengths disagree")]
    Length,
    #[error("the experimental block header is invalid or unsupported")]
    Header,
    #[error("the compressed block is invalid")]
    Codec,
    #[error("the block checksum disagrees")]
    Checksum,
    #[error("block validity or value bytes are not canonical")]
    NonCanonical,
    #[error("the requested value type differs from the block")]
    Kind,
    #[error("the column could not be read: {0}")]
    Read(String),
}
