use super::StockSource;
use crate::archive::chain::columns::PriceField;
use crate::archive::matrix::columns::Leg;
use crate::candles::path_source::PathDayError;
use crate::candles::stock_matrix::StockMinutes;
use crate::clock::sources::Spots;
use std::collections::BTreeSet;
use std::sync::OnceLock;
use time::Date;

#[derive(Debug)]
pub enum OwnSpots {
    Read(Spots),
    Unknown(String),
}

#[derive(Debug)]
pub struct Settlement {
    source: StockSource,
    date: Date,
    minutes: StockMinutes,
    held: BTreeSet<u64>,
    read: OnceLock<Result<OwnSpots, PathDayError>>,
}

impl Settlement {
    pub(super) fn waiting(
        source: &StockSource,
        date: Date,
        (minutes, held): (&StockMinutes, &BTreeSet<u64>),
    ) -> Option<Self> {
        let needs = source.needs;
        let mut listed = minutes.futures.iter();
        let expires = listed.any(|(expiry, _)| *expiry == date);
        let reads_its_own = needs.equity || needs.options || source.cash;
        (expires && !reads_its_own).then(|| Self {
            source: source.clone(),
            date,
            minutes: minutes.clone(),
            held: held.clone(),
            read: OnceLock::new(),
        })
    }

    pub fn spots(&self) -> Result<&OwnSpots, PathDayError> {
        let read = self.read.get_or_init(|| self.read_spots());
        read.as_ref().map_err(PathDayError::clone)
    }

    fn read_spots(&self) -> Result<OwnSpots, PathDayError> {
        let read = match self.source.equity_beside(self.date) {
            Err(error) if error.is_two_scales() => return Ok(OwnSpots::Unknown(error.to_string())),
            read => read?,
        };
        let Some(cash) = read.minutes else {
            return Ok(OwnSpots::Unknown(read.unread.unwrap_or_default()));
        };
        let minutes = StockMinutes {
            equity: Some(cash),
            ..self.minutes.clone()
        };
        let bars = self.source.built(self.date, &minutes, &self.held);
        let bars = bars.map_or(minutes, |(bars, _)| bars);
        let day = self.source.matrix(self.date, &bars);
        let spot = |frame| day.price(frame, 0, Leg::Spot, PriceField::Ltp);
        let samples = (0..day.len()).map(|frame| (day.second(frame), spot(frame)));
        Ok(OwnSpots::Read(samples.collect()))
    }
}
