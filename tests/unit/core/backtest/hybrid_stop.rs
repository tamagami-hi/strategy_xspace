use super::*;

fn cut_loss(activation: i64, base: i64, hard: i64, scaling: i64) -> Document {
    straddle(json!({
        "hybrid_stop_loss": {
            "mode": "cut_loss", "activation_decay_percent": activation,
            "base_sl": base, "hard_sl": hard, "scaling_factor": scaling,
            "trail_down_with_profit": false
        }
    }))
}

fn trailing(mode: &str, distance: i64, on: bool) -> Document {
    straddle(json!({
        "hybrid_stop_loss": {
            "mode": mode, "activation_decay_percent": 50,
            "base_sl": 9_000_000, "hard_sl": 9_000_000, "scaling_factor": 1,
            "trail_down_with_profit": on, "trail_distance_paise": distance
        }
    }))
}

fn exit_at_11_42() -> [Row; 2] {
    both_bought_back(
        time!(11:42:17),
        time!(11:42:16),
        12_690,
        7_600,
        FillReason::OverallSl,
    )
}

fn exit_at_13_59() -> [Row; 2] {
    both_bought_back(
        time!(14:00),
        time!(13:59:59),
        10_510,
        12_115,
        FillReason::OverallSl,
    )
}

fn stop_named(document: &Document) -> Vec<(i64, Value)> {
    let bench = Bench::examples();
    let (folder, _) = bench.run(document, fields(DAY_1, DAY_1));
    events_of(folder.path(), "hybrid_stop")
}

#[test]
fn cut_loss_holds_its_hard_stop_from_the_start_before_any_activation() {
    let document = cut_loss(50, 9_000_000, 1_317_000, 1);
    assert_eq!(run(&document)[2..], exit_at_11_42());
    assert_eq!(
        stop_named(&document),
        [(
            ms(time!(11:42:16)),
            json!({ "stop": "hard", "premium_paise": 1_317_810 })
        )]
    );
}

#[test]
fn cut_loss_lowers_its_base_by_the_rise_past_activation_times_the_strategy_s_factor() {
    let document = cut_loss(1, 1_330_000, 9_000_000, 10_000);
    assert_eq!(run(&document)[2..], exit_at_11_42());
    assert_eq!(
        stop_named(&document),
        [(
            ms(time!(11:42:16)),
            json!({ "stop": "base", "premium_paise": 1_317_810 })
        )]
    );
}

#[test]
fn a_smaller_factor_leaves_the_same_premium_under_its_stop_until_the_later_rise() {
    assert_eq!(
        run(&cut_loss(1, 1_330_000, 9_000_000, 9_000))[2..],
        exit_at_13_59()
    );
}

#[test]
fn cut_loss_s_base_never_applies_below_its_activation() {
    assert_eq!(
        run(&cut_loss(20, 100_000, 9_000_000, 10_000))[2..],
        at_the_time_exit()
    );
}

#[test]
fn trailing_follows_the_lowest_premium_at_the_strategy_s_distance_in_either_mode() {
    for mode in ["protect_profit", "cut_loss"] {
        let document = trailing(mode, 30_000, true);
        assert_eq!(run(&document)[2..], exit_at_11_42(), "{mode}");
        assert_eq!(
            stop_named(&document),
            [(
                ms(time!(11:42:16)),
                json!({ "stop": "trail", "premium_paise": 1_317_810 })
            )]
        );
    }
}

#[test]
fn a_wider_trail_holds_through_that_rise_and_goes_on_following_the_premium_down() {
    assert_eq!(
        run(&trailing("protect_profit", 35_500, true))[2..],
        exit_at_13_59()
    );
}

#[test]
fn a_distance_given_with_trailing_off_does_not_trail() {
    assert_eq!(
        run(&trailing("protect_profit", 30_000, false))[2..],
        at_the_time_exit()
    );
}
