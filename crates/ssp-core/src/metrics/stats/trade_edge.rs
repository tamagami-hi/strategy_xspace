pub fn payoff_ratio(nets: &[i128]) -> Option<f64> {
    let wins = nets.iter().filter(|net| **net > 0).count();
    let losses = nets.iter().filter(|net| **net < 0).count();
    if wins == 0 || losses == 0 {
        return None;
    }
    let average_win = won(nets) as f64 / wins as f64;
    let average_loss = lost(nets) as f64 / losses as f64;
    Some(average_win / average_loss)
}

pub fn profit_factor(nets: &[i128]) -> Option<f64> {
    let losses = lost(nets);
    (losses > 0).then(|| won(nets) as f64 / losses as f64)
}

pub fn expectancy(nets: &[i128]) -> Option<f64> {
    (!nets.is_empty()).then(|| nets.iter().sum::<i128>() as f64 / nets.len() as f64)
}

pub fn system_quality_number(nets: &[i128]) -> Option<f64> {
    if nets.len() < 2 {
        return None;
    }
    let size = nets.len() as f64;
    let centre = expectancy(nets)?;
    let squares: f64 = nets.iter().map(|net| (*net as f64 - centre).powi(2)).sum();
    let deviation = (squares / (size - 1.0)).sqrt();
    (deviation > 0.0).then(|| size.sqrt() * centre / deviation)
}

fn won(nets: &[i128]) -> u128 {
    nets.iter()
        .filter(|net| **net > 0)
        .map(|net| net.unsigned_abs())
        .sum()
}

fn lost(nets: &[i128]) -> u128 {
    nets.iter()
        .filter(|net| **net < 0)
        .map(|net| net.unsigned_abs())
        .sum()
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/trade_edge.rs"]
mod tests;
