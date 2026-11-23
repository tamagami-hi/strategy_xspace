use super::{Kind, SpanName};
use time::macros::date;

#[test]
fn a_stored_file_s_name_gives_its_day_and_kind() {
    let name = SpanName::parse("nsccl.20261105.i3.spn.zst").unwrap();
    assert_eq!(name.date, date!(2026 - 11 - 05));
    assert_eq!(name.kind, Kind::Intraday3);
    assert_eq!(name.to_string(), "nsccl.20261105.i3.spn.zst");
}

#[test]
fn the_end_of_day_file_is_the_one_settlement_kind_and_is_never_a_day_s_own() {
    let name = SpanName::parse("nsccl.20261105.s.spn.zst").unwrap();
    assert!(name.kind.is_settlement());
    assert!(Kind::DAY.iter().all(|kind| !kind.is_settlement()));
    assert_eq!(Kind::DAY.map(Kind::name), ["i1", "i2", "i3", "i4", "i5"]);
}

#[test]
fn any_other_name_is_not_a_span_file() {
    for file in [
        "nsccl.20261105.i6.spn.zst",
        "nsccl.20261305.i1.spn.zst",
        "nsccl.20261105.i1.spn",
        "nsccl.20261105.i1.spn.zst.part",
        "iccl.20261105.i1.spn.zst",
        "ael_05112026.csv",
    ] {
        assert_eq!(SpanName::parse(file), None, "{file}");
    }
}
