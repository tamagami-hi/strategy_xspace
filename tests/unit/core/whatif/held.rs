use super::*;
use crate::archive::chain::columns::Side;
use crate::archive::source::opens;
use crate::candles::calendar::index_days;
use crate::candles::chain::ChainFrame;
use crate::candles::frame::Cell;
use crate::candles::support::{candle_fixtures, copied};
use crate::whatif::clock::{LeastDays, NoClock};
use crate::whatif::days::tests::closed;
use crate::whatif::judge::{Judged, NoDay};
use crate::whatif::lock::Question;
use crate::whatif::made::{Market, Truth, weekdays};
use crate::whatif::openings::open;
use crate::whatif::openings::tests::{asked, record};
use crate::whatif::quoted;
use crate::whatif::quotes::tests::examples;
use crate::whatif::rule::tests::chosen;
use crate::whatif::spot::tests::sessions;
use std::collections::BTreeSet;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use tempfile::TempDir;
use time::macros::date;

const ADMIN: &str = "ad";
const LEAST: LeastDays = LeastDays {
    usual: 3,
    auctions: 3,
    nights: 1,
};

fn what_if() -> PathBuf {
    candle_fixtures().join("WHATIF")
}

struct Rows {
    sessions: Vec<SessionRow>,
    rates: Vec<RiskFreeRateRow>,
    holidays: Vec<HolidayRow>,
}

fn shut() -> Vec<HolidayRow> {
    let days = index_days(&what_if(), "NIFTY").unwrap().days;
    let held: Vec<Date> = days.into_iter().map(|day| day.date).collect();
    closed(&held)
}

fn rows() -> Rows {
    Rows {
        sessions: sessions(),
        rates: vec![RiskFreeRateRow {
            id: 1,
            effective_from: date!(2010 - 01 - 01),
            rate_ppb: 60_000_000,
        }],
        holidays: shut(),
    }
}

impl Rows {
    fn tables(&self) -> Tables<'_> {
        Tables {
            sessions: &self.sessions,
            rates: &self.rates,
            holidays: &self.holidays,
            admin_sha256: ADMIN,
        }
    }

    fn held(&self, root: &Path, index: Index) -> Held<'_> {
        self.read(root, index, LEAST).unwrap()
    }

    fn read(&self, root: &Path, index: Index, least: LeastDays) -> Result<Held<'_>, NotRead> {
        Held::read(root.to_path_buf(), index, self.tables(), least, 2)
    }
}

fn dates<D: ChainPermit>(listing: &Listing<D>) -> Vec<Date> {
    listing.days.iter().map(Permit::date).collect()
}

#[test]
fn the_free_days_are_listed_and_a_locked_file_is_never_opened() {
    let root = copied(&what_if());
    let rows = rows();
    let held = rows.held(root.path(), Index::Nifty);
    let listing = held.free_days();
    assert_eq!(
        dates(&listing),
        [
            date!(2020 - 12 - 29),
            date!(2020 - 12 - 30),
            date!(2020 - 12 - 31),
            date!(2021 - 01 - 05),
            date!(2021 - 01 - 06),
            date!(2021 - 01 - 07),
            date!(2025 - 01 - 02),
        ]
    );
    let left: Vec<usize> = listing.days.iter().map(|day| day.day().days_left).collect();
    assert_eq!(left, [2, 1, 0, 2, 1, 0, 0]);
    let first = held.judged(&listing.days[0]).unwrap();
    assert_eq!(first.minutes.within(0, u64::MAX).count(), 375);
    held.inputs(&listing.days);
    let locked = opens::take(root.path())
        .into_keys()
        .filter(|path| path.to_string_lossy().contains("/2024-"));
    assert_eq!(locked.count(), 0);
}

#[test]
fn the_clock_learns_from_every_free_index_day_with_vix_of_the_evening_before() {
    let rows = rows();
    let held = rows.held(&what_if(), Index::Nifty);
    assert_eq!(held.days_of_the_clock(), 13 + 3);
    let without: Vec<(Date, &str)> = held
        .clock_left_out
        .iter()
        .map(|(date, reason)| (*date, reason.as_str()))
        .collect();
    assert_eq!(
        without,
        [
            (date!(2020 - 12 - 21), "evening_not_held"),
            (date!(2025 - 01 - 01), "no_vix"),
        ]
    );
    let days = held.free_days().days;
    let read = |at: usize| held.judged(&days[at]);
    for (at, vix) in [(0, 14.0), (3, 13.0), (6, 14.0)] {
        let judged = read(at).unwrap();
        assert_eq!(judged.vix, vix, "{:?}", judged.day);
        assert!(judged.cut(judged.hours.open + 300).is_ok());
    }
    let five = LeastDays { usual: 5, ..LEAST };
    let strict = rows.read(&what_if(), Index::Nifty, five).unwrap();
    let few = Judged::read(*days[0].day(), &[], &strict.known());
    assert_eq!(few.unwrap_err(), NoDay::Clock(NoClock::FewDays));
}

#[test]
fn a_file_that_cannot_be_read_is_left_out_by_its_kind() {
    let root = copied(&what_if());
    let chain = root
        .path()
        .join("1MIN/CHAIN/NSE/NIFTY/2020/2020-12-30.bin.zst");
    std::fs::write(&chain, b"not a chain").unwrap();
    let vix = root
        .path()
        .join("1MIN/INDEX/NSE/INDIAVIX/2020/2020-12-22.bin.zst");
    std::fs::remove_file(vix).unwrap();
    let rows = rows();
    let held = rows.held(root.path(), Index::Nifty);
    let listing = held.free_days();
    assert_eq!(listing.days.len(), 6);
    assert_eq!(
        listing.left_out,
        [
            (date!(2020 - 12 - 30), NotListed::NoExpiry),
            (date!(2021 - 01 - 01), NotListed::DayNotHeld),
            (date!(2021 - 01 - 04), NotListed::DayNotHeld),
            (date!(2025 - 01 - 01), NotListed::DayNotHeld),
        ],
        "the last three hold the index alone"
    );
    assert!(
        held.clock_left_out
            .contains(&(date!(2020 - 12 - 23), "no_vix".to_string()))
    );
}

#[test]
fn an_opened_question_reads_its_own_days_and_their_evenings() {
    let rows = rows();
    let mut held = rows.held(&what_if(), Index::Nifty);
    let opened = opened(Question::Rule2024);
    let listing = held.opened_days(&opened);
    assert_eq!(
        dates(&listing),
        [date!(2024 - 01 - 03), date!(2024 - 01 - 04)]
    );
    let read = |held: &Held<'_>, at: usize| held.judged(&listing.days[at]);
    assert_eq!(read(&held, 1).unwrap_err(), "no_vix");
    let clock_days = held.days_of_the_clock();
    held.read_evenings(&listing.days, 2);
    assert_eq!(read(&held, 1).unwrap().vix, 15.0);
    assert_eq!(read(&held, 0).unwrap_err(), "no_vix");
    assert_eq!(held.days_of_the_clock(), clock_days);
}

fn opened(question: Question) -> Opened {
    let (_folder, record) = record();
    open(question, asked(), &record).unwrap()
}

const FRIDAY: Date = date!(2026 - 10 - 23);
const MONDAY: Date = date!(2026 - 10 - 26);
const WEEKEND_MS: u64 = 3 * 86_400_000;

fn the_whole_monday() -> (ChainFrame, TempDir) {
    let market = Market::of(Truth::Moves, weekdays(MONDAY, 2));
    let frames = market.frames(&market.days()[0]);
    let quoted = |cell: &Cell| [cell.close - 5, cell.close + 5];
    let written = frames.iter().enumerate().map(|(minute, frame)| {
        let gone = usize::from(minute >= 200) * 3;
        let sides = frame.calls.iter().zip(&frame.puts);
        let rows = frame.strikes.iter().zip(sides).skip(gone);
        let rows = rows.map(|(strike, (call, put))| (*strike, quoted(call), quoted(put)));
        (
            frame.timestamp_ms + 59_000,
            frame.spot.close,
            rows.collect(),
        )
    });
    let written: Vec<(u64, i64, quoted::Rows)> = written.collect();
    let root = tempfile::tempdir().unwrap();
    let write = |date: Date, minutes: &[(u64, i64, quoted::Rows)], earlier: u64| {
        let frames = minutes.iter();
        let frames = frames.map(|(ms, index, rows)| quoted::frame(ms - earlier, *index, rows));
        let expiry = market.dates[1].to_string();
        let frames: Vec<Vec<u8>> = frames.collect();
        quoted::write_day(root.path(), &date.to_string(), &expiry, &frames);
    };
    write(FRIDAY, &written[..1], WEEKEND_MS);
    write(MONDAY, &written, 0);
    (frames[259].clone(), root)
}

#[test]
fn a_quoted_day_is_judged_on_the_middle_of_a_narrow_bid_and_ask_found_by_its_strike() {
    let rows = rows();
    let (frame, archive) = the_whole_monday();
    let held = rows.held(&what_if(), Index::Nifty);
    let mut held = held.with_quotes(archive.path().to_path_buf()).unwrap();
    let opened = opened(Question::RuleQuotes);
    let listing = held.opened_days(&opened);
    assert_eq!(dates(&listing), [FRIDAY, MONDAY]);
    let monday = &listing.days[1];
    assert_eq!(held.quoted(monday).unwrap_err(), "no_vix");
    held.read_evenings(&listing.days, 2);
    let judged = held.quoted(monday).unwrap();
    let end = judged.hours.open + 260 * 60;
    let prices = judged.prices(end).unwrap();
    assert_eq!(prices.strikes.len(), frame.strikes.len() - 3);
    let at = frame.strikes.iter().position(|strike| *strike == 2_500_000);
    let at = at.unwrap();
    for (side, cell) in [(Side::Call, &frame.calls[at]), (Side::Put, &frame.puts[at])] {
        let price = prices.price(side, 25_000.0).unwrap();
        assert!((price - cell.close as f64 / 100.0).abs() < 1e-9, "{side:?}");
    }
    assert!(judged.unread["quote_wide"] > 0);
    let traded = held.judged(monday);
    assert!(traded.is_err(), "no candle of that day's options is held");
    let days = std::slice::from_ref(monday);
    let (quoted, index_alone) = (held.quoted_inputs(days), held.quoted_inputs(&days[..0]));
    let (quoted, index_alone) = (quoted.unwrap(), index_alone.unwrap());
    assert_eq!(quoted.files, index_alone.files + 1);
}

#[test]
fn what_a_question_would_read_is_known_and_can_be_opened_before_it_is_opened() {
    let root = copied(&what_if());
    let rows = rows();
    let held = rows.held(root.path(), Index::Nifty);
    let asked = held.asked_inputs(Question::Rule2024).unwrap();
    assert_eq!(
        asked.files,
        2 * 18 + 2 + 2,
        "the clock's, two chains, their VIX"
    );
    let locked = opens::take(root.path()).into_keys();
    let locked = locked.filter(|path| path.to_string_lossy().contains("/2024-"));
    assert_eq!(locked.count(), 0, "none is read");
    let chain = root
        .path()
        .join("1MIN/CHAIN/NSE/NIFTY/2024/2024-01-04.bin.zst");
    std::fs::remove_file(&chain).unwrap();
    std::os::unix::fs::symlink("/no/such/file", &chain).unwrap();
    let refused = held.asked_inputs(Question::Rule2024).unwrap_err();
    assert!(refused.contains(&chain.display().to_string()), "{refused}");
    let quoted = held.with_quotes(examples()).unwrap();
    let asked = quoted.asked_inputs(Question::RuleQuotes).unwrap();
    assert_eq!(asked.files, 2 * 18 + 7 + 7);
}

#[test]
fn a_quoted_day_of_a_few_minutes_is_no_day_to_judge() {
    let rows = rows();
    let held = rows.held(&what_if(), Index::Nifty);
    let mut held = held.with_quotes(examples()).unwrap();
    let opened = opened(Question::RuleQuotes);
    let listing = held.opened_days(&opened);
    assert_eq!(listing.days.len(), 7);
    let named = [(date!(2026 - 10 - 27), NotListed::DayNotHeld)];
    assert_eq!(listing.left_out, named, "a trading day with no quotes");
    held.read_evenings(&listing.days, 2);
    let monday = listing.days.iter().find(|day| Permit::date(*day) == MONDAY);
    assert_eq!(held.quoted(monday.unwrap()).unwrap_err(), "short_session");
}

#[test]
fn a_day_is_not_ready_when_too_few_days_or_auctions_stand_before_it() {
    let rows = rows();
    let ready = |least| {
        let held = rows.read(&what_if(), Index::Nifty, least).unwrap();
        let held = held.with_quotes(examples()).unwrap();
        let mut rule = chosen();
        rule.years.iter_mut().for_each(|dials| dials.year += 4);
        let found = held.ready(Question::RuleQuotes, &rule);
        assert_eq!(found.days, found.ready + found.not_ready.len());
        let reasons = found.not_ready.into_iter();
        let (gone, others): (LeftOut, LeftOut) =
            reasons.partition(|(_, reason)| reason == "day_not_held");
        assert_eq!(gone.len(), 1);
        assert_eq!(gone[0].0, date!(2026 - 10 - 27));
        let others = others.into_iter().map(|(_, reason)| reason);
        (found.ready, others.collect::<BTreeSet<String>>())
    };
    let only = |reason: &str| BTreeSet::from([reason.to_string()]);
    assert_eq!(ready(LEAST), (5, only("no_vix")));
    let auctions = 4;
    let few = ready(LeastDays { auctions, ..LEAST });
    assert_eq!(few, (0, only("no_auction_weight")));
    let few = ready(LeastDays { usual: 17, ..LEAST });
    assert_eq!(few, (0, only("few_past_days")));
}

#[test]
fn a_folder_that_is_not_there_or_cannot_be_listed_is_refused_by_its_name() {
    let rows = rows();
    let refused = |root: &Path| rows.read(root, Index::Nifty, LEAST).unwrap_err();
    let gone = Path::new("/no/such/candles");
    assert_eq!(
        refused(gone).to_string(),
        "--candles names no folder: /no/such/candles"
    );
    let root = copied(&what_if());
    let year = root.path().join("1MIN/CHAIN/NSE/NIFTY/2021");
    let allow = |mode| std::fs::set_permissions(&year, Permissions::from_mode(mode)).unwrap();
    allow(0o000);
    let refusal = refused(root.path()).to_string();
    allow(0o755);
    assert!(
        refusal.contains(&year.display().to_string()) && refusal.contains("cannot be listed"),
        "{refusal}"
    );
}

fn with_a_torn_frame(file: &Path) {
    let mut raw = zstd::decode_all(std::fs::File::open(file).unwrap()).unwrap();
    let frame = [1u32.to_le_bytes(), [7; 4]].concat();
    raw.extend((frame.len() as u32).to_le_bytes());
    raw.extend(frame);
    std::fs::write(file, zstd::encode_all(&raw[..], 3).unwrap()).unwrap();
}

#[test]
fn a_frame_the_reader_refuses_is_counted_by_its_reason() {
    let root = copied(&what_if());
    let of = |folder: &str| {
        let file = format!("1MIN/{folder}/2020/2020-12-29.bin.zst");
        root.path().join(file)
    };
    for folder in ["CHAIN/NSE/NIFTY", "INDEX/NSE/NIFTY", "INDEX/NSE/INDIAVIX"] {
        with_a_torn_frame(&of(folder));
    }
    let rows = rows();
    let held = rows.held(root.path(), Index::Nifty);
    let named = |reason: &str| (reason.to_string(), 1);
    let clock = ["index_frame_short_payload", "vix_frame_short_payload"];
    assert_eq!(held.clock_missed, Missed::from(clock.map(named)));
    let days = held.free_days().days;
    let judged = held.judged(&days[0]).unwrap();
    let chain = Missed::from([named("frame_short_payload")]);
    assert_eq!(judged.unread, chain);
    assert!(held.judged(&days[1]).unwrap().unread.is_empty());
}

#[test]
fn a_file_whose_name_is_no_day_s_is_counted() {
    let root = copied(&what_if());
    let rows = rows();
    let year = root.path().join("1MIN/CHAIN/NSE/NIFTY/2021");
    std::fs::write(year.join("notes.txt"), b"").unwrap();
    let held = rows.held(root.path(), Index::Nifty);
    assert_eq!(held.files_skipped, BTreeMap::from([("misnamed", 1)]));
    let archive = copied(&examples());
    let folder = archive.path().join("INDICES/NIFTY");
    std::fs::write(folder.join("2026-10-27.bin.zst.part-1"), b"").unwrap();
    let held = held.with_quotes(archive.path().to_path_buf()).unwrap();
    let both = [("misnamed", 1), ("not_a_day_file", 1)];
    assert_eq!(held.files_skipped, BTreeMap::from(both));
}

#[test]
fn a_day_removed_from_the_files_names_itself_and_whom_it_touches_and_leaves_the_others() {
    let root = copied(&what_if());
    let rows = rows();
    let read = |root: &Path| {
        let held = rows.held(root, Index::Nifty);
        let listing = held.free_days();
        let judged = listing.days.iter().map(|day| {
            let judged = held.judged(day);
            let read = judged.map(|judged| (judged.vix, judged.day.days_left));
            (Permit::date(day), read)
        });
        let judged: BTreeMap<Date, Result<(f64, usize), String>> = judged.collect();
        (judged, listing.left_out, held.clock_left_out)
    };
    let gone = date!(2020 - 12 - 30);
    let (whole, ..) = read(root.path());
    for folder in ["CHAIN/NSE/NIFTY", "INDEX/NSE/NIFTY", "INDEX/NSE/INDIAVIX"] {
        let file = format!("1MIN/{folder}/2020/{gone}.bin.zst");
        std::fs::remove_file(root.path().join(file)).unwrap();
    }
    let (without, left_out, clock) = read(root.path());
    let (before, after) = (date!(2020 - 12 - 29), date!(2020 - 12 - 31));
    assert!(left_out.contains(&(gone, NotListed::DayNotHeld)));
    assert!(left_out.contains(&(before, NotListed::PathNotHeld)));
    assert_eq!(without[&after], Err("evening_not_held".to_string()));
    for (date, reason) in [(gone, "day_not_held"), (after, "evening_not_held")] {
        assert!(clock.contains(&(date, reason.to_string())), "{clock:?}");
    }
    for (date, read) in &whole {
        let touched = [before, gone, after].contains(date);
        assert!(touched || without[date] == *read, "{date}");
    }
}

#[test]
fn the_inputs_have_one_checksum_over_names_and_sizes() {
    let root = copied(&what_if());
    let rows = rows();
    let of = |root: &Path| {
        let held = rows.held(root, Index::Nifty);
        let days = held.free_days().days;
        held.inputs(&days)
    };
    let whole = of(root.path());
    assert_eq!(whole.files, 7 + 2 * 18);
    assert!(whole.bytes > 100_000);
    assert_eq!(whole, of(&what_if()));
    assert_eq!(whole.admin_sha256, ADMIN);
    let chain = root
        .path()
        .join("1MIN/CHAIN/NSE/NIFTY/2020/2020-12-30.bin.zst");
    let mut longer = std::fs::read(&chain).unwrap();
    longer.push(0);
    std::fs::write(&chain, longer).unwrap();
    assert_ne!(of(root.path()).sha256, whole.sha256);
}
