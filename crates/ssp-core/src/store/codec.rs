use super::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    Lz4,
    ZstdLevel1,
}

impl Codec {
    pub(super) fn code(self) -> u8 {
        match self {
            Self::Lz4 => 1,
            Self::ZstdLevel1 => 2,
        }
    }

    pub(super) fn parse(code: u8) -> Result<Self, Error> {
        match code {
            1 => Ok(Self::Lz4),
            2 => Ok(Self::ZstdLevel1),
            _ => Err(Error::Header),
        }
    }

    pub(super) fn bound(self, raw_len: usize) -> usize {
        match self {
            Self::Lz4 => lz4_flex::block::get_maximum_output_size(raw_len),
            Self::ZstdLevel1 => zstd::compress_bound(raw_len),
        }
    }

    pub(super) fn encode_into(self, raw: &[u8], out: &mut [u8]) -> Result<usize, Error> {
        match self {
            Self::Lz4 => lz4_flex::block::compress_into(raw, out).map_err(|_| Error::Codec),
            Self::ZstdLevel1 => {
                zstd::bulk::compress_to_buffer(raw, out, 1).map_err(|_| Error::Codec)
            }
        }
    }

    pub(super) fn decode_into(self, compressed: &[u8], raw: &mut [u8]) -> Result<(), Error> {
        let size = match self {
            Self::Lz4 => {
                lz4_flex::block::decompress_into(compressed, raw).map_err(|_| Error::Codec)?
            }
            Self::ZstdLevel1 => {
                if !compressed.starts_with(&[0x28, 0xb5, 0x2f, 0xfd])
                    || zstd::zstd_safe::find_frame_compressed_size(compressed)
                        .map_err(|_| Error::Codec)?
                        != compressed.len()
                {
                    return Err(Error::Codec);
                }
                zstd::bulk::decompress_to_buffer(compressed, raw).map_err(|_| Error::Codec)?
            }
        };
        if size != raw.len() {
            return Err(Error::Length);
        }
        Ok(())
    }
}
