use super::document::{CheckOn, Document, Entry, SelectionPrice};
use super::expr_texts::candle_issues;
use super::issue::{Code, Issue, Pointer};
use super::series::BarTimeframe;

const NO_QUOTE: &str = "an ohlc run's candles carry no quote";
const GREEK: &str = "an ohlc run works out no option IV or Greek but atm_iv";
const REGIMES: &str = "regimes read the archive's daily table, which an ohlc run does not open";

fn touch_checks(document: &Document) -> Vec<Pointer> {
    let legs = document.legs.len();
    let lazy = Pointer::root().key("lazy_legs");
    let leg_checks = document.every_leg().enumerate().map(|(index, leg)| {
        let at = match index.checked_sub(legs) {
            None => Pointer::root().key("legs").index(index),
            Some(later) => lazy.index(later),
        };
        (at.key("risk").key("check_on"), leg.risk.check_on)
    });
    let overall = document.overall_risk.as_ref().map(|risk| {
        (
            Pointer::root().key("overall_risk").key("check_on"),
            risk.check_on,
        )
    });
    let breakout = match &document.entry {
        Entry::RangeBreakout(rule) => {
            Some((Pointer::root().key("entry").key("check_on"), rule.check_on))
        }
        _ => None,
    };
    leg_checks
        .chain(overall)
        .chain(breakout)
        .filter(|(_, check)| *check == CheckOn::Touch)
        .map(|(path, _)| path)
        .collect()
}

fn delta_strikes(document: &Document) -> Vec<Pointer> {
    let legs = document.legs.len();
    let lazy = Pointer::root().key("lazy_legs");
    document
        .every_leg()
        .enumerate()
        .filter(|(_, leg)| leg.strike.as_ref().is_some_and(|rule| rule.reads_delta()))
        .map(|(index, _)| match index.checked_sub(legs) {
            None => Pointer::root().key("legs").index(index).key("strike"),
            Some(later) => lazy.index(later).key("strike"),
        })
        .collect()
}

pub fn candle_refusals(document: &Document, timeframe: Option<BarTimeframe>) -> Vec<Issue> {
    let refused = |path: &Pointer, message: &str| Issue::new(Code::SeriesForMode, path, message);
    let mut issues: Vec<Issue> = touch_checks(document)
        .iter()
        .map(|path| refused(path, NO_QUOTE))
        .collect();
    if document.selection_price != SelectionPrice::Ltp {
        issues.push(refused(&Pointer::root().key("selection_price"), NO_QUOTE));
    }
    issues.extend(
        delta_strikes(document)
            .iter()
            .map(|path| refused(path, GREEK)),
    );
    if document.filters.regimes.is_some() {
        let path = Pointer::root().key("filters").key("regimes");
        issues.push(refused(&path, REGIMES));
    }
    issues.extend(candle_issues(document, timeframe));
    issues
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/ohlc_run.rs"]
mod tests;
