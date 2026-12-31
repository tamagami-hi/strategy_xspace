use crate::results::ResultsError;
use crate::results::table::{
    Columns, Table, at, dates, days_date, field, optional, optional_strings, strings, text_at,
    values,
};
use crate::whatif::days::Index;
use crate::whatif::luck::Stands;
use crate::whatif::straddle_band::BandDay;
use crate::whatif::watch::Under;
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, UInt16Type, UInt32Type};
use std::path::{Path, PathBuf};

const BAND_FOLDER: &str = "whatif/straddle";
const BAND_SCHEMA: u32 = 1;

impl Table for BandDay {
    const SCHEMA: u32 = BAND_SCHEMA;

    fn fields() -> Vec<Field> {
        let mut fields = vec![
            field("date", DataType::Date32, false),
            field("days_left", DataType::UInt16, false),
        ];
        fields.extend(["version", "source", "sha256"].map(|of| field(of, DataType::Utf8, false)));
        fields.push(field("refused", DataType::Utf8, true));
        fields.extend(["under", "of"].map(|of| field(of, DataType::UInt32, true)));
        fields
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let count = |read: fn(&Stands) -> usize| {
            let counts = rows.iter().map(|row| row.found.as_ref().ok().map(read));
            optional::<UInt32Type, _>(counts.map(|count| count.map(|count| count as u32)))
        };
        let refused = rows
            .iter()
            .map(|row| row.found.as_ref().err().map(String::as_str));
        Ok(vec![
            dates(rows.iter().map(|row| row.date)),
            values::<UInt16Type, _>(rows.iter().map(|row| row.days_left)),
            strings(rows.iter().map(|row| row.under.version.as_str())),
            strings(rows.iter().map(|row| row.under.source.as_str())),
            strings(rows.iter().map(|row| row.under.sha256.as_str())),
            optional_strings(refused),
            count(|stands| stands.under),
            count(|stands| stands.of),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, days_left) = (columns.dates(), columns.u16());
        let [version, source, sha256, refused] = std::array::from_fn(|_| columns.strings());
        let [under, of] = std::array::from_fn(|_| columns.u32());
        let stands = |row: usize| {
            Some(Stands {
                under: at(under, row)? as usize,
                alike: 0,
                of: at(of, row)? as usize,
            })
        };
        let rows = (0..columns.rows()).map(|row| {
            let refused = text_at(refused, row).unwrap_or_default();
            Ok(Self {
                date: days_date("date", date.value(row))?,
                days_left: days_left.value(row),
                under: Under {
                    version: version.value(row).to_string(),
                    source: source.value(row).to_string(),
                    sha256: sha256.value(row).to_string(),
                },
                found: stands(row).ok_or_else(|| refused.to_string()),
            })
        });
        rows.collect()
    }
}

pub fn band_file(data: &Path, index: Index) -> PathBuf {
    let file = format!("{}.parquet", index.name());
    data.join(BAND_FOLDER).join(file)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/band_file.rs"]
mod tests;
