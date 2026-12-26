use super::*;

const SIZES: [f64; 8] = [-1.6, -0.9, -0.4, -0.1, 0.0, 0.3, 0.8, 1.9];

fn days(answer: impl Fn(f64) -> f64) -> Vec<Moved> {
    let clocks = [3.0, 1.0, 2.0, 5.0, 4.0, 2.5, 1.5, 0.5];
    let days = SIZES.into_iter().zip(clocks);
    days.map(|(heights, clock)| Moved {
        heights,
        errors: clock * answer(heights),
        clock,
    })
    .collect()
}

fn read<'a>(days: impl IntoIterator<Item = &'a Moved>) -> Option<Back> {
    let mut all = Days::default();
    days.into_iter().for_each(|day| all.add(1.0, day));
    all.back()
}

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-9, "{found} for {expected}");
}

#[test]
fn what_answers_a_fall_a_rise_and_a_large_move_is_taken_out_each_by_itself() {
    let answers = |size: f64| 0.8 * (-size).max(0.0) - 0.25 * size.max(0.0) + 0.3 * size * size;
    for off_by in [0.0, -0.14, 0.2] {
        let found = read(&days(|size| off_by + answers(size))).unwrap();
        near(found.off_by, off_by);
        near(found.a_fall_adds, 0.8);
        near(found.a_rise_adds, -0.25);
        near(found.its_square_adds, 0.3);
    }
}

#[test]
fn a_day_counts_by_what_the_clock_takes_and_by_how_often_it_is_drawn() {
    let mut days = days(|size| if size == 0.0 { 0.7 } else { 0.1 });
    let mut twice = Days::default();
    for (at, day) in days.iter().enumerate() {
        twice.add(if at == 4 { 2.0 } else { 1.0 }, day);
    }
    let once = read(&days).unwrap();
    days[4].errors *= 2.0;
    days[4].clock *= 2.0;
    let heavier = read(&days).unwrap();
    near(twice.back().unwrap().off_by, heavier.off_by);
    assert!(heavier.off_by > once.off_by + 0.01, "{heavier:?} {once:?}");
}

#[test]
fn days_that_moved_one_way_alone_or_nearly_by_one_size_say_nothing_about_no_move() {
    let all = days(|_| 0.1);
    assert_eq!(read(all.iter().filter(|day| day.heights < 0.0)), None);
    assert_eq!(read(all.iter().filter(|day| day.heights >= 0.0)), None);
    let alike: Vec<Moved> = all
        .iter()
        .map(|day| Moved {
            heights: day.heights.signum(),
            ..*day
        })
        .collect();
    assert_eq!(read(&alike), None);
    let nearly = alike.iter().zip(SIZES).map(|(day, size)| Moved {
        heights: day.heights * (1.0 + 0.01 * size),
        ..*day
    });
    assert_eq!(read(&nearly.collect::<Vec<Moved>>()), None);
    assert_eq!(read(&[]), None);
}
