use super::*;
use std::path::Path;

fn candle_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC")
}

#[test]
fn a_root_whose_minute_folder_lists_is_ok_and_any_other_unreadable() {
    let files = CandleFiles {
        root: candle_root(),
    };
    assert_eq!(files.health(), "ok");
    let elsewhere = CandleFiles {
        root: candle_root().join("1MIN"),
    };
    assert_eq!(elsewhere.health(), "unreadable");
}
