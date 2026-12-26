use super::*;
use crate::whatif::behind::tests::MadeDay;
use crate::whatif::cut::Prices;
use crate::whatif::played::Closes;
use crate::whatif::price::tests::{Play, play};
use time::Date;

struct Told<'a> {
    day: &'a MadeDay,
    open: u64,
    without: Vec<usize>,
}

impl PlayedDay for Told<'_> {
    fn date(&self) -> Date {
        self.day.day.date
    }

    fn expiry(&self) -> Option<Date> {
        None
    }

    fn opened(&self, _: u64) -> Option<f64> {
        None
    }

    fn closes(&self, ends: u64) -> Closes {
        let at = ((ends - self.open) / MINUTE) as usize;
        let index = (!self.without.contains(&at)).then(|| self.day.logs[at].exp());
        Closes { index, vix: None }
    }

    fn traded(&self, _: u64, _: u64) -> Option<Prices> {
        None
    }
}

fn way(without: Vec<usize>, falls_at: Option<usize>) -> RealWay {
    let Play { world, mut today } = play(1);
    let known = world.known(&today, 100);
    if let Some(at) = falls_at {
        today.logs[at..].fill(22_000.0_f64.ln());
    }
    let open = known.hours().open;
    let told = Told {
        day: &today,
        open,
        without,
    };
    RealWay::of(&known, &told)
}

#[test]
fn a_missing_minute_stands_at_the_last_level_and_is_counted() {
    let whole = way(vec![], None);
    assert_eq!((whole.column().minutes(), whole.ended), (276, None));
    let held = way(vec![150, 151, 200], None);
    assert_eq!((held.bridged, held.ended), (3, None));
    let [level, stood] = [&whole, &held].map(|way| way.column().path(0));
    assert_eq!((stood[50], stood[51]), (level[49], level[49]));
    assert_eq!(stood[52..100], level[52..100]);
}

#[test]
fn the_way_ends_at_a_halt_and_where_the_index_is_told_no_more() {
    let halted = way(vec![], Some(180));
    assert_eq!(halted.ended, Some(80));
    let levels = halted.column().path(0);
    assert!((levels[80] - 22_000.0).abs() < 0.01);
    assert!(levels[81..].iter().all(|level| level.is_nan()) && levels.len() == 276);
    let gone = way((150..375).collect(), None);
    assert_eq!((gone.ended, gone.bridged), (Some(49), 0));
}

#[test]
fn a_way_that_ended_ranks_beyond_all_on_its_side_and_moved_as_far_as_it_went() {
    let gone = f32::NAN;
    let values = [100.0, 100.0, 100.0, 90.0, 110.0, 105.0, gone, gone, 99.0];
    let found = moves(&Columns::of(3, &values), 2);
    assert_eq!(found.ranked[..2], [f64::NEG_INFINITY, f64::INFINITY]);
    let by_hand = [0.9_f64, 1.1, 0.99].map(f64::ln);
    for (found, by_hand) in found.moved.iter().zip(by_hand) {
        assert!((found - by_hand).abs() < 1e-6);
    }
    assert_eq!(found.ranked[2], found.moved[2]);
}
