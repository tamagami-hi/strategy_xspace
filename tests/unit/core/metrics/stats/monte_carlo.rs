use super::super::fixture::{expected, trade_nets};
use super::*;

fn plan(sampling: Sampling) -> TradeSequencePlan {
    let all = expected();
    TradeSequencePlan {
        paths: all["monte_carlo"]["paths"].as_u64().expect("paths") as usize,
        seed: all["monte_carlo"]["seed"].as_u64().expect("a seed"),
        sampling,
    }
}

fn assert_outcome(key: &str, sampling: Sampling) {
    let all = expected();
    let wanted = &all["monte_carlo"][key];
    let found = trade_sequence(&trade_nets(), plan(sampling)).expect("known");
    let number = |name: &str| wanted[name].as_f64().expect("a number");
    assert_eq!(found.max_drawdown_p50, number("max_drawdown_p50"));
    assert!((found.max_drawdown_p95 - number("max_drawdown_p95")).abs() <= 1e-6);
    assert_eq!(found.loss_streak_p95, number("loss_streak_p95"));
}

#[test]
fn reshuffled_paths_match_the_python_walk() {
    assert_outcome("reshuffle", Sampling::Reshuffle);
}

#[test]
fn resampled_paths_match_the_python_walk() {
    assert_outcome("resample", Sampling::Resample);
}

#[test]
fn a_seed_gives_the_same_paths_and_another_seed_others() {
    let chosen = plan(Sampling::Resample);
    let nets = trade_nets();
    assert_eq!(trade_sequence(&nets, chosen), trade_sequence(&nets, chosen));
    let other = TradeSequencePlan {
        seed: chosen.seed + 1,
        ..chosen
    };
    assert_ne!(trade_sequence(&nets, chosen), trade_sequence(&nets, other));
}

#[test]
fn all_winners_have_no_drawdown_in_any_order() {
    let found = trade_sequence(&[10, 20, 30, 40], plan(Sampling::Reshuffle)).expect("known");
    assert_eq!(found.max_drawdown_p95, 0.0);
    assert_eq!(found.loss_streak_p95, 0.0);
}

#[test]
fn all_losers_lose_the_whole_sum_in_any_order() {
    let found = trade_sequence(&[-10, -20, -30], plan(Sampling::Reshuffle)).expect("known");
    assert_eq!(found.max_drawdown_p50, 60.0);
    assert_eq!(found.loss_streak_p95, 3.0);
}

#[test]
fn too_few_trades_or_no_paths_are_unknown() {
    assert_eq!(trade_sequence(&[5], plan(Sampling::Reshuffle)), None);
    let none = TradeSequencePlan {
        paths: 0,
        ..plan(Sampling::Resample)
    };
    assert_eq!(trade_sequence(&[5, 6], none), None);
}
