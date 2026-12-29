use super::Pricer;
use crate::whatif::average::Settling;

impl Pricer<'_> {
    pub fn is_beyond(&self, strike: f64) -> bool {
        let place = self.cut.place(strike);
        let points = self.cut.points.first().zip(self.cut.points.last());
        place
            .zip(points)
            .is_none_or(|(place, (first, last))| place < first.x || place > last.x)
    }

    pub fn beyond_from(&self, strike: f64) -> Option<usize> {
        let (first, last) = self.cut.points.first().zip(self.cut.points.last())?;
        (0..self.minutes.len()).find(|at| {
            let minute = &self.minutes[*at];
            let stretch = self.bend.map_or(minute.stretch, |_| 1.0);
            let spots = self
                .paths
                .spot(*at)
                .iter()
                .zip(&self.means[at * self.paths.count..]);
            let is_beyond = |(spot, mean): &(&f32, &f32)| {
                let rest = match minute.settling {
                    None => strike,
                    Some((left, _)) => {
                        let mean = f64::from(**mean);
                        Settling::Part { left, mean }.strike(strike)
                    }
                };
                let away = (rest / (f64::from(**spot) * self.carried)).ln();
                let place = stretch * away / minute.left.sqrt();
                place < first.x || place > last.x
            };
            2 * spots.filter(is_beyond).count() >= self.paths.count
        })
    }
}
