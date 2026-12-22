use crate::archive::halt::Halting;
use std::fs::File;
use std::io::{self, BufReader};
use std::path::Path;
use zstd::stream::read::Decoder;

pub type Reader = Decoder<'static, BufReader<Halting<File>>>;

pub struct Source {
    pub reader: Reader,
    pub compressed_bytes: u64,
}

pub fn open(path: &Path) -> io::Result<Source> {
    #[cfg(test)]
    opens::note(path);
    let file = File::open(path)?;
    let compressed_bytes = file.metadata()?.len();
    Ok(Source {
        reader: Decoder::new(Halting(file))?,
        compressed_bytes,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/source.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/opens.rs"]
pub(crate) mod opens;
