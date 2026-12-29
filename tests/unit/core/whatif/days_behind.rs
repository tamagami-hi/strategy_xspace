use super::*;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::WHOLE as WHOLE_DAY;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::play;

fn near(one: Option<f64>, other: f64) -> bool {
    one.is_some_and(|one| (one - other).abs() < 1e-12)
}

#[test]
fn an_edge_that_rests_on_one_heavy_day_is_told_by_its_share_and_by_how_far_it_moves_without_it() {
    let days = (1..=100).map(|at| (-f64::from(at), 1.0));
    let lines = weighed(days.chain([(-150.0, 3.0)]));
    let mut drawn = vec![-200.0; 20];
    drawn.extend([0.0; 1_980]);
    let found = an_edge(&lines, &drawn, -160.0).unwrap();
    assert_eq!((found.days, found.heaviest), (1, 1.0));
    assert_eq!((found.drawn_beyond, found.beyond), (false, true));
    assert!(near(found.moves_without_it, 1.0 / 3.0));
    assert!(near(found.drawn_off, -1.0 / 3.0));
    let within = an_edge(&lines, &drawn, -140.0).unwrap();
    assert_eq!((within.drawn_beyond, within.beyond), (false, false));
}

#[test]
fn an_edge_made_by_several_days_counts_each_and_the_last_only_for_what_is_missing() {
    let lines = weighed((1..=350).map(|at| (f64::from(at), 1.0)));
    let drawn: Vec<f64> = (0..2_000).map(f64::from).collect();
    let found = an_edge(&lines, &drawn, 3.5).unwrap();
    assert_eq!(found.days, 4);
    assert!(near(Some(found.heaviest), 100.0 / 350.0));
    assert_eq!((found.drawn_beyond, found.beyond), (true, true));
    assert!(near(found.moves_without_it, 0.25));
    assert!(near(found.drawn_off, 19.0 / 4.0 - 1.0));
    let last = an_edge(
        &weighed([(1.0, 0.7), (2.0, 0.5), (3.0, 98.8)].into_iter()),
        &drawn,
        2.0,
    );
    assert!(near(last.map(|edge| edge.heaviest), 0.7));
}

#[test]
fn it_is_asked_where_a_line_is_one_past_day_and_only_there() {
    let play = play(1);
    let seen = |form: Form| {
        let found = asked((&play, &play.today), form, &[30], |start| {
            days_behind(start)
        });
        found.into_iter().next().unwrap().found.unwrap()
    };
    assert_eq!(seen(REMEMBERS), None);
    let seen = seen(WHOLE_DAY).unwrap();
    for end in &seen.ends {
        let end = end.unwrap();
        assert!((1.0..=130.0).contains(&end.worth), "{}", end.worth);
        for edge in end.edges {
            assert!(edge.days >= 1 && edge.heaviest > 0.0 && edge.heaviest <= 1.0);
        }
    }
}

#[test]
fn the_table_counts_the_days_and_names_the_middle_and_the_worst() {
    let edge = |heaviest: f64, beyond: bool| AnEdge {
        drawn_beyond: false,
        beyond,
        days: 3,
        heaviest,
        moves_without_it: Some(-0.1),
        drawn_off: None,
    };
    let day = |heaviest: f64, beyond: bool| DaysBehindSeen {
        date: Date::MIN,
        days_left: 1,
        ends: [
            Some(AtAnEnd {
                worth: 100.0 * heaviest,
                edges: [edge(heaviest, beyond), edge(heaviest, false)],
            }),
            None,
            None,
        ],
    };
    let told = days_behind_json(&[day(0.2, true), day(0.4, false), day(0.9, false)]);
    assert_eq!(told["judges"], json!(false));
    let [first, close] = [0, 2].map(|end: usize| &told["ends"][ENDS[end].0]);
    assert_eq!((&first["days"], &close["days"]), (&json!(3), &json!(0)));
    assert_eq!(close["days_not_asked"], json!(3));
    assert_eq!(first["past_days_worth"]["fewest"], json!(20.0));
    let below = &first["below"];
    assert_eq!(below["real_beyond_the_weighed_edge"], json!(1));
    assert_eq!(below["told_otherwise_by_the_two"], json!(1));
    assert_eq!(first["above"]["told_otherwise_by_the_two"], json!(0));
    let heaviest = &below["share_of_the_heaviest_of_them"];
    assert_eq!(
        (&heaviest["middle"], &heaviest["most"]),
        (&json!(0.4), &json!(0.9))
    );
    assert_eq!(below["the_edge_moves_without_it_by"]["middle"], json!(0.1));
    assert_eq!(below["the_drawn_edge_stands_off_by"]["most"], json!(null));
}
