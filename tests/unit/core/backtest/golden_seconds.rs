use crate::backtest::support::golden::{check, of_folder};
use crate::backtest::support::{Bench, example, fields, opening_second};
use time::macros::date;

#[test]
fn example_a_equals_its_golden() {
    let bench = Bench::examples();
    let range = fields(date!(2026 - 10 - 26), date!(2026 - 10 - 28));
    let (folder, result) = bench.run(&example(), range);
    result.unwrap();
    check("example_a", &of_folder(folder.path(), &bench.registry));
}

#[test]
fn sensex_open_equals_its_golden() {
    let bench = Bench::archive();
    let day = date!(2026 - 10 - 29);
    let (folder, result) = bench.run(&opening_second("SENSEX"), fields(day, day));
    result.unwrap();
    check("sensex_open", &of_folder(folder.path(), &bench.registry));
}
