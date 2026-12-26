use super::*;
use crate::candles::support::candle_fixtures;
use crate::whatif::spot::tests::sessions;

pub(crate) fn examples() -> std::path::PathBuf {
    candle_fixtures().join("../examples")
}

fn trading() -> TradingDays {
    let days = crate::whatif::made::weekdays(date!(2026 - 08 - 24), 60);
    TradingDays::held(
        &crate::whatif::days::tests::calendar(&days),
        Index::Nifty.exchange(),
        &[],
    )
}

fn of(root: &std::path::Path, date: Date) -> QuoteDay {
    let quotes = Quotes::listed(root.to_path_buf(), Index::Nifty).unwrap();
    let listing = quotes.spread_days(&trading());
    let day = listing.days.iter().find(|day| day.day().date == date);
    let hours = Hours::of(&sessions(), Index::Nifty, date).unwrap();
    quotes.read(day.unwrap(), hours).unwrap()
}

#[test]
fn a_quote_has_both_sides_or_says_what_is_wrong_with_it() {
    let both = Quoted::of(Some(9_900), Some(10_100));
    assert_eq!(
        both,
        Quoted::Both {
            bid: 99.0,
            ask: 101.0
        }
    );
    assert_eq!((both.mid(), both.spread()), (Some(100.0), Some(2.0)));
    assert_eq!(Quoted::of(Some(9_900), None), Quoted::OneSided);
    assert_eq!(Quoted::of(Some(0), Some(5)), Quoted::OneSided);
    assert_eq!(Quoted::of(Some(10_100), Some(9_900)), Quoted::Crossed);
    let level = Quoted::of(Some(10_000), Some(10_000));
    assert_eq!((level, level.name()), (Quoted::BidIsAsk, "bid_is_ask"));
    assert_eq!(Quoted::of(None, Some(0)), Quoted::Empty);
    let unread = [
        Quoted::OneSided,
        Quoted::Crossed,
        Quoted::BidIsAsk,
        Quoted::Empty,
    ];
    for unread in unread {
        assert_eq!((unread.mid(), unread.spread()), (None, None));
    }
}

#[test]
fn a_mid_is_a_price_only_where_its_spread_is_narrow_enough() {
    let frame = QuoteFrame {
        strikes: vec![24_950.0, 25_000.0],
        calls: vec![
            Quoted::of(Some(9_500), Some(10_500)),
            Quoted::of(Some(9_400), Some(10_600)),
        ],
        puts: vec![
            Quoted::of(Some(9_900), Some(10_100)),
            Quoted::of(Some(0), Some(10)),
        ],
    };
    let narrow = frame.prices(Some(JUDGED_SPREAD));
    assert_eq!(narrow.strikes, frame.strikes);
    assert_eq!(narrow.calls, [Some(100.0), None]);
    assert_eq!(narrow.puts, [Some(100.0), None]);
    let every = frame.prices(None);
    assert_eq!(every.calls, [Some(100.0), Some(100.0)]);
    assert_eq!(every.puts, [Some(100.0), None]);
    let mut unread = Missed::new();
    frame.unread(JUDGED_SPREAD, &mut unread);
    let expected = [("quote_one_sided", 1), ("quote_wide", 1)];
    assert_eq!(
        unread,
        expected
            .map(|(reason, count)| (reason.to_string(), count))
            .into()
    );
}

#[test]
fn september_and_october_make_the_spreads_november_and_december_check_them() {
    let of = |date| Part::of(date);
    assert_eq!(of(date!(2026 - 08 - 31)), None);
    assert_eq!(of(date!(2026 - 09 - 01)), Some(Part::Made));
    assert_eq!(of(date!(2026 - 10 - 31)), Some(Part::Made));
    assert_eq!(of(date!(2026 - 11 - 01)), Some(Part::Checked));
    assert_eq!(of(date!(2026 - 12 - 31)), Some(Part::Checked));
    assert_eq!(of(date!(2027 - 01 - 01)), None);
}

#[test]
fn only_days_from_september_2026_lend_their_quotes() {
    let archive = candle_fixtures().join("../archive");
    let quotes = Quotes::listed(archive, Index::Nifty).unwrap();
    assert_eq!(
        quotes.dates(),
        [
            date!(2026 - 08 - 27),
            date!(2026 - 08 - 31),
            date!(2026 - 09 - 01),
            date!(2026 - 10 - 29),
        ]
    );
    let listing = quotes.spread_days(&trading());
    let days: Vec<Date> = listing.days.iter().map(|day| day.day().date).collect();
    assert_eq!(days, [date!(2026 - 09 - 01), date!(2026 - 10 - 29)]);
    let expiries = quotes.expiries(&quotes.dates());
    let known: Vec<Date> = expiries.into_keys().collect();
    assert_eq!(
        known,
        [date!(2026 - 09 - 01), date!(2026 - 10 - 29)],
        "the strike axes of August are untrusted"
    );
    let quotes = Quotes::listed(examples(), Index::Nifty).unwrap();
    let listing = quotes.spread_days(&trading());
    let left: Vec<usize> = listing.days.iter().map(|day| day.day().days_left).collect();
    assert_eq!(left, [1, 0, 4, 3, 2, 1, 4]);
}

#[test]
fn a_second_the_archive_repeats_or_refuses_is_counted_with_the_day() {
    let date = date!(2026 - 10 - 27);
    let open = crate::clock::unix_second(date, time::macros::time!(9:15)) * 1_000;
    let rows = vec![(2_500_000, [9_900, 10_100], [9_400, 9_600])];
    let second = |at: u64| crate::whatif::quoted::frame(open + at * 1_000, 2_500_000, &rows);
    let torn = second(9)[..40].to_vec();
    let frames = [second(0), second(1), second(1), torn, second(59)];
    let root = tempfile::tempdir().unwrap();
    let day = date.to_string();
    crate::whatif::quoted::write_day(root.path(), &day, &day, &frames);
    let read = of(root.path(), date);
    let counted = [("frame_refused", 1), ("frame_repeated", 1)];
    let counted = counted.map(|(reason, frames)| (reason.to_string(), frames));
    assert_eq!(read.missed, Missed::from(counted));
    assert_eq!(read.frames.len(), 1);
}

#[test]
fn a_minute_is_read_at_its_last_second_and_never_from_the_next() {
    let day = of(&examples(), date!(2026 - 10 - 26));
    let open = crate::clock::unix_second(date!(2026 - 10 - 26), time::macros::time!(9:15));
    let minute = |count: u64| open + 60 * count;
    let ends: Vec<u64> = day.frames.keys().map(|end| (end - open) / 60).collect();
    assert_eq!(
        ends,
        [1, 6, 10, 31, 148, 196, 231, 285, 286, 296, 316, 317],
        "the index closes at 15:15 since August 2026"
    );
    assert_eq!(day.minutes.at(minute(6)), Some(24_986.40));
    assert_eq!(day.minutes.at(minute(5)), None, "09:20:00.300 is not 09:19");
    let frame = &day.frames[&minute(6)];
    let at = frame.strikes.iter().position(|strike| *strike == 25_000.0);
    let at = at.unwrap();
    assert_eq!(
        frame.calls[at],
        Quoted::Both {
            bid: 101.40,
            ask: 101.60
        }
    );
    assert_eq!(frame.puts[at].mid(), Some(96.925));
    assert_eq!(frame.strikes.len(), 11);
}
