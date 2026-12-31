use crate::market_table::rows::MarketError;
use crate::results::ResultsError;
use crate::results::table::{
    Columns, Table, at, dates, days_date, field, optional, optional_strings, read_table, strings,
    text_at, values,
};
use crate::whatif::days::Index;
use crate::whatif::form::After;
use crate::whatif::judging::DECIDES;
use crate::whatif::luck::Stands;
use crate::whatif::mark::EDGE;
use crate::whatif::past_file::replace;
use crate::whatif::seen::ENDS;
use crate::whatif::watch::{Found, Missed, Under, Watched};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Float64Type, UInt16Type, UInt32Type};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use time::Date;

const WATCH_FOLDER: &str = "whatif/watch";
const WATCH_SCHEMA: u32 = 1;
const OUTER_90: usize = 20;
const OUTER_50: usize = 4;
const CLOSE: usize = ENDS.len() - 1;

fn of_after<T>(row: &Watched, after: usize, read: fn(&Missed) -> T) -> Option<T> {
    row.found.as_ref().ok()?.missed[after].as_ref().map(read)
}

fn of_end(row: &Watched, end: usize, read: fn(&Stands) -> usize) -> Option<u32> {
    let stands = row.found.as_ref().ok()?.ends[end].as_ref();
    stands.map(|stands| read(stands) as u32)
}

impl Table for Watched {
    const SCHEMA: u32 = WATCH_SCHEMA;

    fn fields() -> Vec<Field> {
        let mut fields = vec![
            field("date", DataType::Date32, false),
            field("start", DataType::UInt16, false),
            field("days_left", DataType::UInt16, false),
            field("version", DataType::Utf8, false),
            field("source", DataType::Utf8, false),
            field("sha256", DataType::Utf8, false),
            field("refused", DataType::Utf8, true),
        ];
        for after in After::MARKED.map(After::name) {
            fields.push(field(&format!("options_{after}"), DataType::UInt32, true));
            for of in ["moves", "keeps", "rule"] {
                fields.push(field(&format!("{of}_{after}"), DataType::Float64, true));
            }
        }
        for (end, _) in ENDS {
            for of in ["under", "alike", "of"] {
                fields.push(field(&format!("{of}_{end}"), DataType::UInt32, true));
            }
        }
        fields
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let mut columns = vec![
            dates(rows.iter().map(|row| row.date)),
            values::<UInt16Type, _>(rows.iter().map(|row| row.start)),
            values::<UInt16Type, _>(rows.iter().map(|row| row.days_left)),
            strings(rows.iter().map(|row| row.under.version.as_str())),
            strings(rows.iter().map(|row| row.under.source.as_str())),
            strings(rows.iter().map(|row| row.under.sha256.as_str())),
            optional_strings(
                rows.iter()
                    .map(|row| row.found.as_ref().err().map(String::as_str)),
            ),
        ];
        let means: [fn(&Missed) -> f64; 3] = [|of| of.moves, |of| of.keeps, |of| of.rule];
        for after in 0..After::MARKED.len() {
            let options = rows.iter().map(|row| of_after(row, after, |of| of.options));
            columns.push(optional::<UInt32Type, _>(options));
            for mean in means {
                let means = rows.iter().map(|row| of_after(row, after, mean));
                columns.push(optional::<Float64Type, _>(means));
            }
        }
        let counts: [fn(&Stands) -> usize; 3] = [|of| of.under, |of| of.alike, |of| of.of];
        for end in 0..ENDS.len() {
            for count in counts {
                let counts = rows.iter().map(|row| of_end(row, end, count));
                columns.push(optional::<UInt32Type, _>(counts));
            }
        }
        Ok(columns)
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, start, days_left) = (columns.dates(), columns.u16(), columns.u16());
        let [version, source, sha256, refused] = std::array::from_fn(|_| columns.strings());
        let missed: [_; After::MARKED.len()] = std::array::from_fn(|_| {
            let options = columns.u32();
            let means: [_; 3] = std::array::from_fn(|_| columns.primitive::<Float64Type>());
            (options, means)
        });
        let ends: [[_; 3]; ENDS.len()] =
            std::array::from_fn(|_| std::array::from_fn(|_| columns.u32()));
        let found = |row: usize| Found {
            missed: missed.each_ref().map(|(options, [moves, keeps, rule])| {
                Some(Missed {
                    options: at(options, row)?,
                    moves: at(moves, row)?,
                    keeps: at(keeps, row)?,
                    rule: at(rule, row)?,
                })
            }),
            ends: ends.each_ref().map(|counts| {
                let [under, alike, of] = counts.map(|count| at(count, row));
                Some(Stands {
                    under: under? as usize,
                    alike: alike? as usize,
                    of: of? as usize,
                })
            }),
        };
        let rows = (0..columns.rows()).map(|row| {
            Ok(Watched {
                date: days_date("date", date.value(row))?,
                start: start.value(row),
                days_left: days_left.value(row),
                under: Under {
                    version: version.value(row).to_string(),
                    source: source.value(row).to_string(),
                    sha256: sha256.value(row).to_string(),
                },
                found: text_at(refused, row).map_or_else(|| Ok(found(row)), |why| Err(why.into())),
            })
        });
        rows.collect()
    }
}

pub fn watch_file(data: &Path, index: Index) -> PathBuf {
    let file = format!("{}.parquet", index.name());
    data.join(WATCH_FOLDER).join(file)
}

pub fn read_watched<T: Table>(path: &Path) -> Result<Vec<T>, ResultsError> {
    match path.exists() {
        true => read_table(path),
        false => Ok(Vec::new()),
    }
}

pub fn write_watched<T: Table>(path: &Path, rows: &[T]) -> Result<(), MarketError> {
    replace(path, rows)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counted {
    pub days: usize,
    pub within_90: usize,
    pub within_50: usize,
    pub below: usize,
    pub above: usize,
}

impl Counted {
    fn add(&mut self, stands: Stands) {
        self.days += 1;
        self.within_90 += usize::from(stands.is_within(OUTER_90));
        self.within_50 += usize::from(stands.is_within(OUTER_50));
        self.below += usize::from(stands.is_below(EDGE));
        self.above += usize::from(stands.is_above(EDGE));
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Record {
    pub since: Option<Date>,
    pub days: usize,
    pub closed_outside: usize,
    pub starts: BTreeMap<u16, [Counted; ENDS.len()]>,
}

pub fn record(rows: &[Watched], version: &str) -> Record {
    let mut record = Record::default();
    let its = rows.iter().filter(|row| row.under.version == version);
    for (row, found) in its.filter_map(|row| Some((row, row.found.as_ref().ok()?))) {
        let since = record.since.map_or(row.date, |since| since.min(row.date));
        record.since = Some(since);
        let counted = record.starts.entry(row.start).or_default();
        for (counted, stands) in counted.iter_mut().zip(found.ends) {
            stands.into_iter().for_each(|stands| counted.add(stands));
        }
    }
    if let Some(decides) = record.starts.get(&(DECIDES as u16)) {
        let close = decides[CLOSE];
        record.days = close.days;
        record.closed_outside = close.below + close.above;
    }
    record
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/watch_file.rs"]
mod tests;
