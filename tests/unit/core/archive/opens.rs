use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Count {
    pub opened: u32,
    pub headers: u32,
}

impl Count {
    pub(crate) fn decodes(&self) -> u32 {
        self.opened - self.headers
    }
}

static OPENS: Mutex<BTreeMap<PathBuf, Count>> = Mutex::new(BTreeMap::new());

fn counted(path: &Path, add: impl FnOnce(&mut Count)) {
    let mut opens = OPENS.lock().unwrap_or_else(PoisonError::into_inner);
    add(opens.entry(path.to_path_buf()).or_default());
}

pub(crate) fn note(path: &Path) {
    counted(path, |count| count.opened += 1);
}

pub(crate) fn note_header(path: &Path) {
    counted(path, |count| count.headers += 1);
}

pub(crate) fn take(root: &Path) -> BTreeMap<PathBuf, Count> {
    let mut opens = OPENS.lock().unwrap_or_else(PoisonError::into_inner);
    let under: Vec<PathBuf> = opens
        .keys()
        .filter(|path| path.starts_with(root))
        .cloned()
        .collect();
    under
        .into_iter()
        .filter_map(|path| {
            let count = opens.remove(&path)?;
            let relative = path.strip_prefix(root).ok()?.to_path_buf();
            Some((relative, count))
        })
        .collect()
}

#[cfg(test)]
mod counting {
    use super::*;
    use crate::candles::read::{chain_header, read_chain};
    use crate::candles::support::{OVERLAP_CHAIN, copied, ohlc, place};

    #[test]
    fn counts_every_open_and_header_under_its_root() {
        let root = copied(&ohlc());
        let day = place(OVERLAP_CHAIN);
        read_chain(root.path(), &day).unwrap();
        read_chain(root.path(), &day).unwrap();
        chain_header(root.path(), &day).unwrap();
        let counts = take(root.path());
        let count = counts
            .get(Path::new(OVERLAP_CHAIN))
            .copied()
            .unwrap_or_default();
        assert_eq!(
            count,
            Count {
                opened: 3,
                headers: 1
            }
        );
        assert_eq!(count.decodes(), 2);
        assert!(take(root.path()).is_empty());
    }
}
