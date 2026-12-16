use super::{CandleDecisions, LeftOutSource, decide, list_candle_sources, scan_candle_root};
use crate::archive::support::fixtures;
use crate::candles::names::{Place, Segment};
use crate::registry::candle_keys::{
    BSE_STOCK_FUTURE, NOT_A_TRADINGSYMBOL, OTHER_KIND, OTHER_VIX, STOCK_OPTION,
};
use crate::registry::candles::register_candles;
use crate::registry::writer::RegistryWriter;
use crate::scan::{ScanKind, ScanState};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const CONTENT_OR_RETIRED: [&str; 5] = [
    STOCK_OPTION,
    BSE_STOCK_FUTURE,
    OTHER_KIND,
    OTHER_VIX,
    NOT_A_TRADINGSYMBOL,
];

fn registered_left_out(root: &Path) -> BTreeMap<String, LeftOutSource> {
    let folder = tempfile::tempdir().unwrap();
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    let registered = register_candles(root, &mut writer).unwrap();
    let mut left = registered.left_out;
    left.retain(|_, source| !CONTENT_OR_RETIRED.contains(&source.reason.as_str()));
    left
}

#[test]
fn the_decisions_equal_registration_s_without_reading_a_day_but_the_equity_headers() {
    for root in ["OHLC", "SIDS"] {
        let root = fixtures().join("candles").join(root);
        let mut records = Vec::new();
        let (listing, decisions) = scan_candle_root(&root, |record| records.push(record));
        assert!(listing.listed() > 0);
        assert_eq!(
            decisions.left_out,
            registered_left_out(&root),
            "{}",
            root.display()
        );
        let equity_dates: BTreeSet<_> = listing
            .by_date
            .iter()
            .filter(|(_, places)| places.iter().any(|place| place.segment == Segment::Equity))
            .map(|(date, _)| *date)
            .collect();
        let recorded: BTreeSet<_> = records.iter().map(|record| record.date).collect();
        assert_eq!(recorded, equity_dates);
        for record in &records {
            assert_eq!(record.kind, ScanKind::Candle);
            assert_eq!(record.source, "OHLC/1MIN/EQUITY/NSE");
            assert_eq!(record.state, ScanState::Accepted, "{record:?}");
        }
    }
}

#[test]
fn m_and_m_s_chain_is_kept_as_its_stock_s_by_its_folder() {
    let root = fixtures().join("candles/SIDS");
    let mut stocks = BTreeSet::new();
    let (listing, decisions) = scan_candle_root(&root, |record| {
        stocks.extend(super::stocks_of(&record));
    });
    assert!(stocks.contains("M&M"), "{stocks:?}");
    let places: Vec<&Place> = listing.by_date.values().flatten().collect();
    let chain = places
        .iter()
        .find(|place| place.segment == Segment::Chain && place.folder.as_deref() == Some("M_M"))
        .unwrap();
    assert_eq!(decide(chain, &stocks), Ok(()));
    assert!(!decisions.left_out.contains_key("OHLC/1MIN/CHAIN/NSE/M_M"));
    let mut unlisted = CandleDecisions::default();
    unlisted.decide_date(&[(*chain).clone()], &BTreeSet::new());
    assert!(unlisted.left_out.contains_key("OHLC/1MIN/CHAIN/NSE/M_M"));
    assert_eq!(list_candle_sources(&root).listed(), listing.listed());
}
