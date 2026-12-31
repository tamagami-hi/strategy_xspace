use super::{ResultsError, SSP_SCHEMA};
use crate::instrument::InstrumentKey;
use arrow::array::{
    Array, ArrayRef, AsArray, BooleanArray, Decimal128Array, MapArray, PrimitiveArray, StringArray,
};
use arrow::datatypes::{
    ArrowPrimitiveType, DataType, Date32Type, Decimal128Type, Field, Int8Type, Int16Type,
    Int32Type, Int64Type, Schema, UInt16Type, UInt32Type,
};
use arrow::record_batch::RecordBatch;
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::metadata::KeyValue;
use parquet::file::properties::WriterProperties;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use time::Date;

pub const SCHEMA_KEY: &str = "ssp_schema";
pub const MARKET_SCHEMA: u32 = 1;
pub const NANO_PRECISION: u8 = 38;
const UNIX_EPOCH_JULIAN_DAY: i32 = 2_440_588;

pub trait Table: Sized {
    const SCHEMA: u32 = SSP_SCHEMA;
    fn fields() -> Vec<Field>;
    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError>;
    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError>;
}

pub fn write_table<T: Table>(path: &Path, rows: &[T]) -> Result<(), ResultsError> {
    write_table_noting(path, rows, &[])
}

pub fn write_table_noting<T: Table>(
    path: &Path,
    rows: &[T],
    notes: &[(&str, &str)],
) -> Result<(), ResultsError> {
    let schema = Arc::new(Schema::new(T::fields()));
    let batch = RecordBatch::try_new(schema.clone(), T::columns(rows)?)?;
    let mut kept = vec![KeyValue::new(SCHEMA_KEY.to_string(), T::SCHEMA.to_string())];
    let noted = |(key, value): &(&str, &str)| KeyValue::new(key.to_string(), value.to_string());
    kept.extend(notes.iter().map(noted));
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::default()))
        .set_key_value_metadata(Some(kept))
        .build();
    let mut writer = ArrowWriter::try_new(File::create(path)?, schema, Some(properties))?;
    writer.write(&batch)?;
    writer.close()?;
    Ok(())
}

pub fn read_table<T: Table>(path: &Path) -> Result<Vec<T>, ResultsError> {
    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(path)?)?;
    let found = builder
        .metadata()
        .file_metadata()
        .key_value_metadata()
        .and_then(|entries| entries.iter().find(|entry| entry.key == SCHEMA_KEY))
        .map(|entry| entry.value.clone().unwrap_or_default());
    match found {
        None => return Err(ResultsError::NoSchema),
        Some(version) if version != T::SCHEMA.to_string() => {
            return Err(ResultsError::UnknownSchema {
                found: version,
                expected: T::SCHEMA,
            });
        }
        Some(_) => {}
    }
    let expected = T::fields();
    let actual: Vec<&Field> = builder
        .schema()
        .fields()
        .iter()
        .map(AsRef::as_ref)
        .collect();
    if actual.len() != expected.len() || actual.iter().zip(&expected).any(|(a, e)| *a != e) {
        let names: Vec<&str> = actual.iter().map(|field| field.name().as_str()).collect();
        return Err(ResultsError::Columns {
            names: names.join(", "),
            expected: T::SCHEMA,
        });
    }
    let mut rows = Vec::new();
    for batch in builder.build()? {
        let batch = batch?;
        rows.extend(T::rows(&mut Columns::new(&batch))?);
    }
    Ok(rows)
}

pub fn field(name: &str, data_type: DataType, nullable: bool) -> Field {
    Field::new(name, data_type, nullable)
}

pub fn nano_type() -> DataType {
    DataType::Decimal128(NANO_PRECISION, 0)
}

pub fn reason_type() -> DataType {
    DataType::Dictionary(Box::new(DataType::Int32), Box::new(DataType::Utf8))
}

pub fn labels_type() -> DataType {
    let entries = Field::new(
        "entries",
        DataType::Struct(
            vec![
                Field::new("key", DataType::Utf8, false),
                Field::new("value", DataType::Utf8, false),
            ]
            .into(),
        ),
        false,
    );
    DataType::Map(Arc::new(entries), false)
}

pub fn date_days(date: Date) -> i32 {
    date.to_julian_day() - UNIX_EPOCH_JULIAN_DAY
}

pub fn days_date(column: &'static str, days: i32) -> Result<Date, ResultsError> {
    days.checked_add(UNIX_EPOCH_JULIAN_DAY)
        .and_then(|julian| Date::from_julian_day(julian).ok())
        .ok_or(ResultsError::Value {
            column,
            value: days.to_string(),
        })
}

pub fn nanos<I: IntoIterator<Item = Option<i128>>>(values: I) -> Result<ArrayRef, ResultsError> {
    let array = values
        .into_iter()
        .collect::<Decimal128Array>()
        .with_precision_and_scale(NANO_PRECISION, 0)?;
    Ok(Arc::new(array))
}

pub fn dates<I: IntoIterator<Item = Date>>(values: I) -> ArrayRef {
    Arc::new(PrimitiveArray::<Date32Type>::from_iter_values(
        values.into_iter().map(date_days),
    ))
}

pub fn optional_dates<I: IntoIterator<Item = Option<Date>>>(values: I) -> ArrayRef {
    Arc::new(
        values
            .into_iter()
            .map(|value| value.map(date_days))
            .collect::<PrimitiveArray<Date32Type>>(),
    )
}

pub fn strings<'a, I: IntoIterator<Item = &'a str>>(values: I) -> ArrayRef {
    Arc::new(StringArray::from_iter_values(values))
}

pub fn optional_strings<'a, I: IntoIterator<Item = Option<&'a str>>>(values: I) -> ArrayRef {
    Arc::new(values.into_iter().collect::<StringArray>())
}

pub fn keys<'a, I: IntoIterator<Item = &'a InstrumentKey>>(values: I) -> ArrayRef {
    Arc::new(
        values
            .into_iter()
            .map(|key| Some(key.to_string()))
            .collect::<StringArray>(),
    )
}

pub fn optional_keys<'a, I: IntoIterator<Item = Option<&'a InstrumentKey>>>(values: I) -> ArrayRef {
    Arc::new(
        values
            .into_iter()
            .map(|key| key.map(ToString::to_string))
            .collect::<StringArray>(),
    )
}

pub fn bools<I: IntoIterator<Item = bool>>(values: I) -> ArrayRef {
    Arc::new(values.into_iter().map(Some).collect::<BooleanArray>())
}

pub fn values<T: ArrowPrimitiveType, I: IntoIterator<Item = T::Native>>(values: I) -> ArrayRef {
    Arc::new(PrimitiveArray::<T>::from_iter_values(values))
}

pub fn optional<T: ArrowPrimitiveType, I: IntoIterator<Item = Option<T::Native>>>(
    values: I,
) -> ArrayRef {
    Arc::new(values.into_iter().collect::<PrimitiveArray<T>>())
}

pub struct Columns<'a> {
    batch: &'a RecordBatch,
    next: usize,
}

impl<'a> Columns<'a> {
    pub fn new(batch: &'a RecordBatch) -> Self {
        Self { batch, next: 0 }
    }

    pub fn rows(&self) -> usize {
        self.batch.num_rows()
    }

    fn take(&mut self) -> &'a ArrayRef {
        let column = self.batch.column(self.next);
        self.next += 1;
        column
    }

    pub fn primitive<T: ArrowPrimitiveType>(&mut self) -> &'a PrimitiveArray<T> {
        self.take().as_primitive::<T>()
    }

    pub fn i8(&mut self) -> &'a PrimitiveArray<Int8Type> {
        self.primitive()
    }

    pub fn i16(&mut self) -> &'a PrimitiveArray<Int16Type> {
        self.primitive()
    }

    pub fn i32(&mut self) -> &'a PrimitiveArray<Int32Type> {
        self.primitive()
    }

    pub fn i64(&mut self) -> &'a PrimitiveArray<Int64Type> {
        self.primitive()
    }

    pub fn u16(&mut self) -> &'a PrimitiveArray<UInt16Type> {
        self.primitive()
    }

    pub fn u32(&mut self) -> &'a PrimitiveArray<UInt32Type> {
        self.primitive()
    }

    pub fn dates(&mut self) -> &'a PrimitiveArray<Date32Type> {
        self.primitive()
    }

    pub fn nanos(&mut self) -> &'a PrimitiveArray<Decimal128Type> {
        self.primitive()
    }

    pub fn bools(&mut self) -> &'a BooleanArray {
        self.take().as_boolean()
    }

    pub fn strings(&mut self) -> &'a StringArray {
        self.take().as_string::<i32>()
    }

    pub fn reasons(&mut self) -> Vec<&'a str> {
        let dictionary = self.take().as_dictionary::<Int32Type>();
        let names = dictionary.values().as_string::<i32>();
        dictionary
            .keys()
            .values()
            .iter()
            .map(|key| names.value(*key as usize))
            .collect()
    }

    pub fn labels(&mut self) -> &'a MapArray {
        self.take().as_map()
    }
}

pub fn at<T: ArrowPrimitiveType>(column: &PrimitiveArray<T>, row: usize) -> Option<T::Native> {
    column.is_valid(row).then(|| column.value(row))
}

pub fn text_at(column: &StringArray, row: usize) -> Option<&str> {
    column.is_valid(row).then(|| column.value(row))
}

fn parsed_key(text: &str) -> Result<InstrumentKey, ResultsError> {
    InstrumentKey::parse(text).map_err(|_| ResultsError::Value {
        column: "key",
        value: text.to_string(),
    })
}

pub fn key_at(column: &StringArray, row: usize) -> Result<InstrumentKey, ResultsError> {
    parsed_key(text_at(column, row).unwrap_or_default())
}

pub fn optional_key_at(
    column: &StringArray,
    row: usize,
) -> Result<Option<InstrumentKey>, ResultsError> {
    text_at(column, row).map(parsed_key).transpose()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/table.rs"]
mod tests;
