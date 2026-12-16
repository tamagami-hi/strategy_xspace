use super::support::{FIRST, LAST, NEXT, btst, positional};
use crate::backtest::support::golden::{check, of_folder};
use crate::backtest::support::{Bench, fields};
use crate::spec::document::Document;
use time::Date;

fn recorded(name: &str, document: &Document, (from, to): (Date, Date)) {
    let bench = Bench::holds("steady");
    let (folder, result) = bench.run(document, fields(from, to));
    result.unwrap();
    check(name, &of_folder(folder.path(), &bench.registry));
}

#[test]
fn btst_equals_its_golden() {
    recorded("btst", &btst(), (FIRST, NEXT));
}

#[test]
fn positional_equals_its_golden() {
    recorded("positional", &positional(4, 1, "09:16:00"), (FIRST, LAST));
}
