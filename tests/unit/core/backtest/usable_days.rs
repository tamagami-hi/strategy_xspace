use crate::archive::layout::{Underlying, list_chain_days};
use crate::backtest::expressions::chain_dates;
use crate::backtest::run_source::readable_chain;
use crate::calendar::days::IndexDay;
use crate::results::daily::DayStatus;
use std::path::Path;
use time::Date;
use time::macros::date;

const UNTRUSTED: Date = date!(2026 - 08 - 27);
const GOOD: Date = date!(2026 - 09 - 01);
const REFUSED: Date = date!(2026 - 09 - 02);

fn archive(into: &Path) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let folder = into.join("INDICES/NIFTY");
    std::fs::create_dir_all(&folder).unwrap();
    for (root, date) in [
        ("archive", UNTRUSTED),
        ("archive", GOOD),
        ("broken/no_header", REFUSED),
    ] {
        let name = format!("{date}.bin.zst");
        let from = fixtures.join(root).join("INDICES/NIFTY").join(&name);
        std::fs::copy(from, folder.join(&name)).unwrap();
    }
}

#[test]
fn a_run_its_warm_up_and_an_optional_chain_agree_on_every_day() {
    let root = tempfile::tempdir().unwrap();
    archive(root.path());
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let listing = list_chain_days(root.path(), Some(nifty)).unwrap();
    for allowed in [false, true] {
        let warmed = chain_dates(root.path(), nifty, date!(2027 - 01 - 01), allowed).unwrap();
        let mut decided = Vec::new();
        for files in listing.days.clone() {
            let date = files.date;
            let left_out = IndexDay::read(files).left_out(allowed);
            let usable = left_out.is_none();
            assert_eq!(
                readable_chain(root.path(), nifty, date, allowed),
                usable,
                "{date}"
            );
            assert_eq!(warmed.contains(&date), usable, "{date}");
            decided.push((date, left_out.map(|(status, _)| status)));
        }
        let untrusted = (!allowed).then_some(DayStatus::AxisUntrusted);
        let expected = vec![
            (UNTRUSTED, untrusted),
            (GOOD, None),
            (REFUSED, Some(DayStatus::NoData)),
        ];
        assert_eq!(decided, expected, "untrusted allowed: {allowed}");
    }
}
