use super::*;
use crate::whatif::behind::named_tests::moves_of;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::judge::Missed;
use crate::whatif::paths::Paths;
use crate::whatif::price::tests::{Play, play};
use crate::whatif::spreads::{self, SpreadsOfDay, spreads_json};
use serde_json::{Value, json};
use time::Date;
use time::macros::date;

const HEIGHT: f32 = 0.0085;

fn every_place() -> Vec<Place> {
    let mut places = Vec::new();
    for in_the_money in [false, true] {
        for group in Group::ALL {
            for speed in Speed::ALL {
                for reach in Reach::ALL {
                    places.push(Place {
                        in_the_money,
                        group,
                        speed,
                        reach,
                    });
                }
            }
        }
    }
    places
}

fn share_of(place: usize) -> f64 {
    0.1 + 0.001 * place as f64
}

fn quoted(date: Date, times: f64, largest: [f64; 2]) -> SpreadsOfDay {
    let places = every_place().into_iter().enumerate();
    let quoted = places.flat_map(|(at, place)| {
        [Side::Call, Side::Put].map(|side| spreads::Spread {
            place,
            side,
            way: Way::Fall,
            rupees: 1.0,
            share: (times * share_of(at)) as f32,
        })
    });
    SpreadsOfDay {
        date,
        days_left: 1,
        largest,
        minutes: 1,
        spreads: quoted.collect(),
        uncounted: Missed::new(),
    }
}

fn written() -> Value {
    let mut report = spreads_json(&[
        quoted(date!(2026 - 09 - 07), 1.0, [0.02, 0.0]),
        quoted(date!(2026 - 09 - 08), 1.0, [0.0, 0.02]),
        quoted(date!(2026 - 09 - 09), 1.0, [0.0, 0.02]),
        quoted(date!(2026 - 11 - 09), 3.0, [0.02, 0.02]),
    ]);
    report["underlying"] = json!("NIFTY");
    report["commit"] = json!("not read here");
    report
}

fn read(report: &Value) -> Result<SpreadTable, String> {
    SpreadTable::read(report.to_string().as_bytes(), Index::Nifty)
}

#[test]
fn read_are_the_cells_of_the_months_it_was_made_on_with_calls_and_puts_together() {
    let table = read(&written()).unwrap();
    assert_eq!(table.fast_days, [1, 2]);
    assert_eq!(table.cells.len(), every_place().len());
    for (at, place) in every_place().iter().enumerate() {
        let cell = table.cells[place];
        assert!((cell.share - share_of(at)).abs() < 1e-6, "{place:?}");
        assert_eq!(cell.days, 3);
    }
}

#[test]
fn a_table_of_another_index_or_with_a_cell_nobody_knows_is_refused() {
    let refused = |change: &dyn Fn(&mut Value)| {
        let mut report = written();
        change(&mut report);
        read(&report).unwrap_err()
    };
    let other = refused(&|report| report["underlying"] = json!("SENSEX"));
    assert!(other.contains("SENSEX"), "{other}");
    let whole = |report: &Value| {
        let cells = report["cells"].as_array().unwrap();
        cells
            .iter()
            .position(|cell| (&cell["part"], &cell["option"]) == (&json!("made"), &json!("both")))
            .unwrap()
    };
    for (field, value, why) in [
        ("reach", json!("to_3"), "to_3"),
        ("share_middle", json!(0.0), "holds nothing"),
        ("days", json!(0), "holds nothing"),
    ] {
        let told = refused(&|report| {
            let at = whole(report);
            report["cells"][at][field] = value.clone();
        });
        assert!(told.contains(why), "{told}");
    }
    let twice = refused(&|report| {
        let cell = report["cells"][whole(report)].clone();
        report["cells"].as_array_mut().unwrap().push(cell);
    });
    assert!(twice.contains("twice"), "{twice}");
    let made = refused(&|report| report["days"] = json!({}));
    assert!(made.contains("made on"), "{made}");
}

struct Line {
    days_left: usize,
    from: usize,
    spots: Vec<f32>,
}

impl Line {
    fn still(days_left: usize, from: usize) -> Self {
        let Play { today, .. } = play(days_left);
        let index = (today.logs[from].exp() * 100.0).round() / 100.0;
        Self {
            days_left,
            from,
            spots: vec![index as f32; 376 - from],
        }
    }

    fn spreads<T>(&self, test: impl FnOnce(&Spreads<'_>) -> T) -> T {
        let Play { world, today } = play(self.days_left);
        let known = world.known(&today, self.from);
        let behind = world.behind(today.day, REMEMBERS);
        let minutes = self.spots.len();
        let columns = [
            self.spots.clone(),
            vec![HEIGHT; minutes],
            vec![1.0; minutes],
        ];
        let paths = Paths::of(self.from, 1, columns);
        let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
        test(&Spreads {
            table: &read(&written()).unwrap(),
            known: &known,
            behind: &behind,
            pricer: &pricer,
        })
    }

    fn place(&self, of: Contract, minute: usize) -> Place {
        self.spreads(|spreads| {
            let found = spreads.at(of, (0, minute)).unwrap();
            let at = [spreads.pricer.path_at(0, minute)];
            let share = found.rupees / spreads.pricer.each(of, minute, &at)[0];
            let place = ((share - 0.1) / 0.001).round() as usize;
            assert!((share - share_of(place)).abs() < 2e-6, "{share}");
            every_place()[place]
        })
    }
}

fn of(side: Side, strike: f64) -> Contract {
    Contract { side, strike }
}

#[test]
fn a_spread_is_the_cell_of_its_distance_and_side_times_the_price() {
    let line = Line::still(1, 100);
    let (minute, slots) = (20, (375.0 - 120.0) / 5.0);
    let left = moves_of(slots).powi(2) + 1.0;
    for (usual, reach) in [
        (0.2, Reach::Half),
        (0.8, Reach::One),
        (1.6, Reach::Two),
        (2.1, Reach::Beyond),
    ] {
        for (side, sign) in [(Side::Call, 1.0), (Side::Put, -1.0)] {
            let carried = line.spreads(|spreads| spreads.pricer.carried(0, 20));
            let forward = f64::from(line.spots[0]) * carried;
            let away = usual * f64::from(HEIGHT) * left.sqrt();
            let out = line.place(of(side, forward * (sign * away).exp()), minute);
            let within = line.place(of(side, forward * (-sign * away).exp()), minute);
            assert_eq!((out.reach, within.reach), (reach, reach), "{usual}");
            assert_eq!((out.in_the_money, within.in_the_money), (false, true));
            assert_eq!((out.speed, out.group), (Speed::Usual, Group::OneLeft));
        }
    }
}

#[test]
fn in_the_money_is_told_from_the_futures_price_and_not_the_index() {
    let line = Line::still(1, 100);
    let index = f64::from(line.spots[0]);
    let forward = index * line.spreads(|spreads| spreads.pricer.carried(0, 20));
    let between = (index + forward) / 2.0;
    assert!(forward > index + 50.0);
    let [call, put] =
        [Side::Call, Side::Put].map(|side| line.place(of(side, between), 20).in_the_money);
    assert_eq!((call, put), (true, false));
}

#[test]
fn the_speed_is_the_line_s_own_last_minute_against_the_usual_one() {
    let usual = f64::from(HEIGHT) * moves_of(0.2);
    for (times, speed) in [
        (0.8, Speed::Usual),
        (1.5, Speed::Quick),
        (-1.5, Speed::Quick),
        (2.6, Speed::Fast),
    ] {
        let mut line = Line::still(1, 100);
        let moved = line.spots[0] * (1.0 + times * usual) as f32;
        line.spots[30..].fill(moved);
        let at = |minute| line.place(of(Side::Put, 25_000.0), minute).speed;
        assert_eq!([29, 30, 31].map(at), [Speed::Usual, speed, Speed::Usual]);
        line.spots[31..].fill(20_000.0);
        assert_eq!(line.place(of(Side::Put, 25_000.0), 30).speed, speed);
    }
}

#[test]
fn an_expiry_day_has_cells_of_its_own_and_its_last_hour_too() {
    let line = Line::still(0, 200);
    let group = |minute| line.place(of(Side::Call, 25_000.0), minute).group;
    assert_eq!(
        [0, 114, 115, 170].map(group),
        [
            Group::ExpiryDay,
            Group::ExpiryDay,
            Group::LastHour,
            Group::LastHour,
        ]
    );
}

#[test]
fn a_spread_is_no_less_than_a_tick() {
    let found = Line::still(1, 100).spreads(|spreads| {
        let far = of(Side::Call, 26_500.0);
        let at = [spreads.pricer.path_at(0, 10)];
        let price = spreads.pricer.each(far, 10, &at)[0];
        (price, spreads.at(far, (0, 10)).unwrap())
    });
    assert!(found.0 < 0.2, "{found:?}");
    assert_eq!((found.1.rupees, found.1.days), (0.05, 3));
}

#[test]
fn what_was_not_measured_has_no_spread_and_says_why() {
    let at_the_money = of(Side::Call, 25_000.0);
    let names = |line: &Line, minutes: [usize; 3]| {
        line.spreads(|spreads| {
            let found = spreads.along(at_the_money, (0, line.spots.len() - 1));
            assert_eq!(found.len(), line.spots.len());
            minutes.map(|minute| found[minute].err().map(NoSpread::name))
        })
    };
    let unmeasured = Some("spread_not_measured");
    assert_eq!(
        names(&Line::still(1, 3), [0, 1, 2]),
        [unmeasured, unmeasured, None]
    );
    assert_eq!(
        names(&Line::still(0, 300), [73, 74, 75]),
        [None, None, unmeasured]
    );
    let mut halted = Line::still(1, 100);
    halted.spots[40..60].fill(f32::NAN);
    let told = names(&halted, [39, 40, 60]);
    assert_eq!(told, [None, Some("no_price"), Some("no_index")]);
    Line::still(1, 100).spreads(|spreads| {
        let mut table = spreads.table.clone();
        table.cells.retain(|place, _| place.reach != Reach::Half);
        let without = Spreads {
            table: &table,
            ..*spreads
        };
        let found = without.at(at_the_money, (0, 10));
        assert_eq!(found.err(), Some(NoSpread::NotMeasured));
    });
}
