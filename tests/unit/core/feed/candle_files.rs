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

mod minutes {
    use super::super::*;
    use crate::archive::source::opens::take;
    use crate::candles::frame::{Cell, IV};
    use crate::candles::read::{Rows, read_candles, read_chain};
    use crate::candles::support::{candle_fixtures, copied, ohlc, place};
    use crate::feed::FeedError;
    use crate::instrument::InstrumentKey;
    use std::path::Path;
    use time::Date;
    use time::macros::date;

    const OVERLAP: Date = date!(2026 - 10 - 29);
    const WIDE: Date = date!(2024 - 03 - 28);
    const CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst";

    fn sids() -> PathBuf {
        candle_fixtures().join("SIDS")
    }

    fn key(text: &str) -> InstrumentKey {
        InstrumentKey::parse(text).unwrap()
    }

    fn files(root: &Path) -> CandleFiles {
        CandleFiles {
            root: root.to_path_buf(),
        }
    }

    fn of(day: &DayMinutes, instrument: usize) -> Vec<(u64, Cell)> {
        day.rows
            .iter()
            .filter(|row| row.instrument == instrument)
            .map(|row| (row.start_ms, row.cell))
            .collect()
    }

    fn held(stamps: impl Iterator<Item = (u64, Cell)>) -> Vec<(u64, Cell)> {
        stamps.filter(|(_, cell)| cell.exists()).collect()
    }

    fn candle_cells(
        root: &Path,
        relative: &str,
        pick: impl Fn(&crate::candles::header::Instrument) -> bool,
    ) -> Vec<(u64, Cell)> {
        let day = read_candles(root, &place(relative), Rows::All).unwrap();
        let row = day.header.instruments.iter().position(pick).unwrap();
        held(
            day.reading
                .frames
                .iter()
                .map(|frame| (frame.timestamp_ms, frame.cells[row])),
        )
    }

    fn option_key(
        root: &Path,
        relative: &str,
        kind: &str,
        venue: &str,
        side: &str,
    ) -> (String, Vec<(u64, Cell)>) {
        let day = read_chain(root, &place(relative)).unwrap();
        let strike_at = 1;
        let strike = day.reading.frames[0].strikes[strike_at];
        let cells = held(day.reading.frames.iter().map(|frame| {
            let cells = if side == "CE" {
                &frame.calls
            } else {
                &frame.puts
            };
            (frame.timestamp_ms, cells[strike_at])
        }));
        let text = format!(
            "{kind}:{venue}:{}:{}:{strike}:{side}",
            day.header.underlying, day.header.expiry_date
        );
        (text, cells)
    }

    #[test]
    fn each_kind_of_key_reads_the_minutes_its_own_file_holds() {
        let root = ohlc();
        let (option, option_cells) = option_key(&root, CHAIN, "OPT", "NFO", "PE");
        let keys = [
            key("IDX:NSE:NIFTY"),
            key(&option),
            key("FUT:NFO:NIFTY:2026-11-24"),
            key("IDX:NSE:INDIAVIX"),
            key("FUT:NFO:NIFTY:2026-12-29"),
        ];
        let day = files(&root).minutes(&keys, OVERLAP).unwrap();
        let spot = candle_cells(
            &root,
            "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst",
            |_| true,
        );
        let future = candle_cells(
            &root,
            "1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst",
            |i| i.kind == "future" && i.expiry == Some(date!(2026 - 11 - 24)),
        );
        let vix = candle_cells(
            &root,
            "1MIN/INDEX/NSE/INDIAVIX/2026/2026-10-29.bin.zst",
            |_| true,
        );
        assert!(!option_cells.is_empty() && !future.is_empty());
        assert_eq!(of(&day, 0), spot);
        assert_eq!(of(&day, 1), option_cells);
        assert_eq!(of(&day, 2), future);
        assert_eq!(of(&day, 3), vix);
        let far = candle_cells(
            &root,
            "1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst",
            |i| i.kind == "future" && i.expiry == Some(date!(2026 - 12 - 29)),
        );
        assert!(!far.is_empty() && far != future);
        assert_eq!(of(&day, 4), far);
        let order: Vec<(u64, usize)> = day
            .rows
            .iter()
            .map(|r| (r.start_ms, r.instrument))
            .collect();
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(order, sorted);
    }

    #[test]
    fn a_stock_a_bse_option_and_future_and_a_stock_option_read_their_own_files() {
        let root = ohlc();
        let stock = candle_cells(&root, "1MIN/EQUITY/NSE/2024/2024-03-28.bin.zst", |i| {
            i.symbol == "NSE:RELIANCE-EQ"
        });
        let (sensex, sensex_cells) = option_key(
            &root,
            "1MIN/CHAIN/BSE/SENSEX/2024/2024-03-28.bin.zst",
            "OPT",
            "BFO",
            "CE",
        );
        let future = candle_cells(
            &root,
            "1MIN/FUTURES/BSE/SENSEX/2024/2024-03-28.bin.zst",
            |i| i.kind == "future",
        );
        let keys = [
            key("EQ:NSE:RELIANCE"),
            key(&sensex),
            key("FUT:BFO:SENSEX:2024-04-26"),
        ];
        let day = files(&root).minutes(&keys, WIDE).unwrap();
        assert!(!stock.is_empty() && !sensex_cells.is_empty() && !future.is_empty());
        assert_eq!(of(&day, 0), stock);
        assert_eq!(of(&day, 1), sensex_cells);
        assert_eq!(of(&day, 2), future);
        let (stock_option, cells) = option_key(
            &sids(),
            "1MIN/CHAIN/NSE/M_M/2026/2026-10-29.bin.zst",
            "SOPT",
            "NFO",
            "CE",
        );
        assert!(stock_option.starts_with("SOPT:NFO:M&M:"));
        let day = files(&sids())
            .minutes(&[key(&stock_option)], OVERLAP)
            .unwrap();
        assert!(!cells.is_empty());
        assert_eq!(of(&day, 0), cells);
    }

    #[test]
    fn a_value_whose_flag_is_off_is_none_never_zero() {
        let chain = read_chain(&ohlc(), &place(CHAIN)).unwrap();
        let expiry = chain.header.expiry_date;
        let every: Vec<InstrumentKey> = chain.reading.frames[0]
            .strikes
            .iter()
            .flat_map(|strike| {
                ["CE", "PE"].map(|side| key(&format!("OPT:NFO:NIFTY:{expiry}:{strike}:{side}")))
            })
            .collect();
        let day = files(&ohlc()).minutes(&every, OVERLAP).unwrap();
        let without_iv: Vec<&Minute> = day.rows.iter().filter(|r| r.cell.flags & IV == 0).collect();
        assert!(!without_iv.is_empty());
        assert!(without_iv.iter().all(|row| row.cell.iv().is_none()));
        let spot = files(&ohlc())
            .minutes(&[key("IDX:NSE:NIFTY")], OVERLAP)
            .unwrap();
        assert!(spot.rows.iter().all(|row| row.cell.oi().is_none()));
    }

    #[test]
    fn an_option_of_another_expiry_has_no_rows_and_its_chain_is_never_decoded() {
        let root = copied(&ohlc());
        let other = key("OPT:NFO:NIFTY:2026-11-10:2420000:CE");
        let day = files(root.path()).minutes(&[other], OVERLAP).unwrap();
        assert!(day.rows.is_empty());
        let counts = take(root.path());
        let chain = counts.get(Path::new(CHAIN)).copied().unwrap_or_default();
        assert_eq!(chain.headers, 1);
        assert_eq!(chain.decodes(), 0);
    }

    #[test]
    fn a_hundred_stocks_open_the_days_equity_file_once() {
        let root = copied(&ohlc());
        let mut keys = vec![key("EQ:NSE:M&M"), key("EQ:NSE:RELIANCE"), key("EQ:NSE:TCS")];
        keys.extend((0..97).map(|at| key(&format!("EQ:NSE:STOCK{at}"))));
        let day = files(root.path()).minutes(&keys, WIDE).unwrap();
        let instruments: std::collections::BTreeSet<usize> =
            day.rows.iter().map(|r| r.instrument).collect();
        assert_eq!(instruments, [0, 1, 2].into_iter().collect());
        let counts = take(root.path());
        let equity = counts
            .get(Path::new("1MIN/EQUITY/NSE/2024/2024-03-28.bin.zst"))
            .copied()
            .unwrap_or_default();
        assert_eq!(equity.decodes(), 1);
    }

    #[test]
    fn a_bse_stock_future_never_opens_an_nse_file() {
        let root = copied(&sids());
        let bse = "1MIN/FUTURES/BSE/INFY/2026/2026-10-29.bin.zst";
        let nse = root.path().join("1MIN/FUTURES/NSE/INFY/2026");
        std::fs::create_dir_all(&nse).unwrap();
        std::fs::copy(root.path().join(bse), nse.join("2026-10-29.bin.zst")).unwrap();
        let header = read_candles(root.path(), &place(bse), Rows::All)
            .unwrap()
            .header;
        let expiry = header
            .instruments
            .iter()
            .find(|i| i.kind == "future")
            .and_then(|i| i.expiry)
            .unwrap();
        let future = key(&format!("SFUT:BFO:INFY:{expiry}"));
        take(root.path());
        let day = files(root.path()).minutes(&[future], OVERLAP).unwrap();
        assert!(!day.rows.is_empty());
        let counts = take(root.path());
        assert!(
            counts
                .keys()
                .any(|path| path.starts_with("1MIN/FUTURES/BSE"))
        );
        assert!(
            !counts
                .keys()
                .any(|path| path.starts_with("1MIN/FUTURES/NSE"))
        );
    }

    #[test]
    fn a_refused_file_answers_source_refused_naming_it_and_its_day() {
        let option = key("OPT:NFO:NIFTY:2026-11-03:2420000:CE");
        for case in ["torn_tail", "zstd_checksum", "header_underlying"] {
            let root = candle_fixtures().join("broken").join(case);
            let refused = files(&root).minutes(&[option], OVERLAP).unwrap_err();
            let FeedError::SourceRefused(said) = &refused else {
                panic!("{case}: {refused:?}");
            };
            assert!(said.contains(CHAIN), "{case}: {said}");
            assert!(said.contains("2026-10-29"), "{case}: {said}");
            assert_eq!(refused.code(), "source_refused");
            assert_eq!(refused.status(), 422);
        }
    }

    #[test]
    fn no_file_that_day_and_a_file_that_does_not_list_the_key_give_no_rows() {
        let keys = [
            key("IDX:NSE:NIFTY"),
            key("FUT:NFO:NIFTY:2027-01-26"),
            key("EQ:BSE:RELIANCE"),
        ];
        let none = files(&ohlc())
            .minutes(&keys, date!(2026 - 10 - 30))
            .unwrap();
        assert!(none.rows.is_empty());
        let unlisted = files(&ohlc()).minutes(&keys[1..], OVERLAP).unwrap();
        assert!(unlisted.rows.is_empty());
        assert_eq!(unlisted.refused_frames, 0);
    }

    #[test]
    fn frames_refused_inside_a_good_file_are_counted() {
        let root = candle_fixtures().join("broken/off_minute");
        let option = key("OPT:NFO:NIFTY:2026-11-03:2420000:CE");
        let day = files(&root).minutes(&[option], OVERLAP).unwrap();
        assert_eq!(day.refused_frames, 1);
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_entered_is_refused_and_never_read_as_a_day_without_a_file() {
    use std::os::unix::fs::PermissionsExt;
    let root = crate::candles::support::copied(&candle_root());
    let files = CandleFiles {
        root: root.path().to_path_buf(),
    };
    let shut = root.path().join("1MIN/INDEX/NSE/NIFTY/2026");
    let mode = |bits| std::fs::set_permissions(&shut, PermissionsExt::from_mode(bits)).unwrap();
    let keys = [InstrumentKey::parse("IDX:NSE:NIFTY").unwrap()];
    mode(0o000);
    let is_root = std::fs::read_dir(&shut).is_ok();
    let read = files.minutes(&keys, time::macros::date!(2026 - 10 - 29));
    mode(0o755);
    if is_root {
        return;
    }
    let error = read.unwrap_err();
    assert_eq!(error.code(), "source_refused");
    assert!(
        error
            .to_string()
            .contains("1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst"),
        "{error}"
    );
}
