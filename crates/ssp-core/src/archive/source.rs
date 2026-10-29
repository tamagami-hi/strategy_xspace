use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;
use zstd::stream::read::Decoder;

pub struct Source {
    pub reader: Decoder<'static, BufReader<File>>,
    pub compressed_bytes: u64,
}

pub fn open(path: &Path) -> io::Result<Source> {
    let file = File::open(path)?;
    let compressed_bytes = file.metadata()?.len();
    Ok(Source {
        reader: Decoder::new(file)?,
        compressed_bytes,
    })
}

impl Source {
    pub fn read_all(mut self) -> io::Result<Vec<u8>> {
        let mut raw = Vec::new();
        self.reader.read_to_end(&mut raw)?;
        Ok(raw)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/source.rs"]
mod tests;
