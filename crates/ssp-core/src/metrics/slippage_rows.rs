use super::stats::tail::quantile;
use serde::Serialize;

const BINS: i64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Bin {
    pub from_paise: i64,
    pub to_paise: i64,
    pub fills: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Distribution {
    pub n: u64,
    pub min_paise: Option<i64>,
    pub p25_paise: Option<f64>,
    pub median_paise: Option<f64>,
    pub p75_paise: Option<f64>,
    pub p95_paise: Option<f64>,
    pub max_paise: Option<i64>,
    pub bins: Vec<Bin>,
}

fn bins(sorted: &[i64]) -> Vec<Bin> {
    let (Some(low), Some(high)) = (sorted.first(), sorted.last()) else {
        return Vec::new();
    };
    let width = (high - low + 1).div_euclid(BINS) + i64::from((high - low + 1) % BINS != 0);
    (0..BINS)
        .map(|place| {
            let from = low + place * width;
            let to = from + width;
            let fills = sorted
                .iter()
                .filter(|value| (from..to).contains(*value))
                .count();
            Bin {
                from_paise: from,
                to_paise: to,
                fills: fills as u64,
            }
        })
        .collect()
}

pub fn distribution(values: &[i64]) -> Distribution {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let floats: Vec<f64> = sorted.iter().map(|value| *value as f64).collect();
    Distribution {
        n: sorted.len() as u64,
        min_paise: sorted.first().copied(),
        p25_paise: quantile(&floats, 0.25),
        median_paise: quantile(&floats, 0.5),
        p75_paise: quantile(&floats, 0.75),
        p95_paise: quantile(&floats, 0.95),
        max_paise: sorted.last().copied(),
        bins: bins(&sorted),
    }
}
