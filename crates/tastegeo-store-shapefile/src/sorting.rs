//! Bounded property ordering. Retain keys and record offsets, never whole geometries.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use shapefile::dbase::{FieldValue, Record};
use tastegeo_datastore_api::{Capability, SortBy, SortDirection, StoreError};

const MAX_SORT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug)]
enum Atom {
    Null,
    Boolean(bool),
    Integer(i64),
    Number(f64),
    Text(Vec<u16>),
    Date([u32; 6]),
    Instant(i64),
}

impl Atom {
    fn read(value: &FieldValue) -> Result<Self, StoreError> {
        Ok(match value {
            FieldValue::Character(None)
            | FieldValue::Numeric(None)
            | FieldValue::Float(None)
            | FieldValue::Logical(None)
            | FieldValue::Date(None) => Self::Null,
            FieldValue::Character(Some(value)) | FieldValue::Memo(value) => {
                Self::Text(value.encode_utf16().collect())
            }
            FieldValue::Logical(Some(value)) => Self::Boolean(*value),
            FieldValue::Integer(value) => Self::Integer(i64::from(*value)),
            FieldValue::Numeric(Some(value))
            | FieldValue::Currency(value)
            | FieldValue::Double(value) => Self::number(*value)?,
            FieldValue::Float(Some(value)) => Self::number(f64::from(*value))?,
            FieldValue::Date(Some(value)) => {
                Self::Date([value.year(), value.month(), value.day(), 0, 0, 0])
            }
            FieldValue::DateTime(value) => Self::Date([
                value.date().year(),
                value.date().month(),
                value.date().day(),
                value.time().hours(),
                value.time().minutes(),
                value.time().seconds(),
            ]),
        })
    }

    fn number(value: f64) -> Result<Self, StoreError> {
        if value.is_finite() {
            Ok(Self::Number(value))
        } else {
            Err(StoreError::InvalidFeature)
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Null, Self::Null) => Ordering::Equal,
            (Self::Null, _) => Ordering::Less,
            (_, Self::Null) => Ordering::Greater,
            (Self::Boolean(a), Self::Boolean(b)) => a.cmp(b),
            (Self::Integer(a), Self::Integer(b)) | (Self::Instant(a), Self::Instant(b)) => a.cmp(b),
            (Self::Number(a), Self::Number(b)) => a.total_cmp(b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Date(a), Self::Date(b)) => a.cmp(b),
            // A DBF column has one physical type. The tag keeps Ord total even
            // for heterogeneous synthetic test values; it is not type coercion.
            _ => self.tag().cmp(&other.tag()),
        }
    }

    fn tag(&self) -> u8 {
        match self {
            Self::Null => 0,
            Self::Boolean(_) => 1,
            Self::Integer(_) => 2,
            Self::Number(_) => 3,
            Self::Text(_) => 4,
            Self::Date(_) => 5,
            Self::Instant(_) => 6,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_keys_match_null_first_java_string_and_numeric_ordering() {
        assert_eq!(Atom::Null.compare(&Atom::Boolean(false)), Ordering::Less);
        // Java compares UTF-16 units, which differs from UTF-8 byte order here.
        let supplementary = Atom::read(&FieldValue::Character(Some("\u{10000}".into()))).unwrap();
        let bmp = Atom::read(&FieldValue::Character(Some("\u{e000}".into()))).unwrap();
        assert_eq!(supplementary.compare(&bmp), Ordering::Less);
        assert_eq!(
            Atom::number(-0.0)
                .unwrap()
                .compare(&Atom::number(0.0).unwrap()),
            Ordering::Less
        );
        assert_eq!(
            Atom::number(f64::NAN).unwrap_err(),
            StoreError::InvalidFeature
        );
        let early = shapefile::dbase::DateTime::new(
            shapefile::dbase::Date::new(31, 12, 2025),
            shapefile::dbase::Time::new(23, 59, 59),
        );
        let late = shapefile::dbase::DateTime::new(
            shapefile::dbase::Date::new(1, 1, 2026),
            shapefile::dbase::Time::new(0, 0, 0),
        );
        assert_eq!(
            Atom::read(&FieldValue::DateTime(early))
                .unwrap()
                .compare(&Atom::read(&FieldValue::DateTime(late)).unwrap()),
            Ordering::Less
        );
    }

    #[test]
    fn heap_discards_only_worse_records_and_rejects_budget_exhaustion() {
        let sort = [SortBy {
            property: "name".into(),
            direction: SortDirection::Ascending,
        }];
        let record = |name: &str| {
            let mut value = Record::default();
            value.insert("name".into(), FieldValue::Character(Some(name.into())));
            value
        };
        let mut heap = SortRecords::new(1, 1, 100);
        for (index, name) in [(4, "z"), (3, "a"), (2, "a"), (0, "m")] {
            heap.offer(
                index,
                Some(&record(name)),
                &sort,
                &std::collections::BTreeMap::new(),
            )
            .unwrap();
        }
        assert_eq!(heap.entries.len(), 2);
        assert_eq!(
            heap.page(1, &tokio_util::sync::CancellationToken::new())
                .unwrap(),
            [3]
        );
        let mut heap = SortRecords::new(0, 1, 1);
        heap.bytes = MAX_SORT_BYTES;
        assert_eq!(
            heap.offer(
                0,
                Some(&record("a")),
                &sort,
                &std::collections::BTreeMap::new()
            ),
            Err(StoreError::ScanLimitExceeded)
        );
    }
}

#[derive(Debug)]
struct Entry {
    keys: Vec<(Atom, SortDirection)>,
    record: u64,
    bytes: usize,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Entry {}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Entry {
    fn cmp(&self, other: &Self) -> Ordering {
        for ((a, direction), (b, _)) in self.keys.iter().zip(&other.keys) {
            let order = a.compare(b);
            let order = if *direction == SortDirection::Descending {
                order.reverse()
            } else {
                order
            };
            if !order.is_eq() {
                return order;
            }
        }
        self.keys
            .len()
            .cmp(&other.keys.len())
            .then_with(|| self.record.cmp(&other.record))
    }
}

pub(super) struct SortRecords {
    entries: BinaryHeap<Entry>,
    keep: usize,
    bytes: usize,
}

impl SortRecords {
    pub(super) fn new(offset: u64, limit: u64, count: u64) -> Self {
        Self {
            entries: BinaryHeap::new(),
            keep: usize::try_from(offset.saturating_add(limit).min(count)).unwrap_or(usize::MAX),
            bytes: 0,
        }
    }

    pub(super) fn offer(
        &mut self,
        record: u64,
        values: Option<&Record>,
        sort: &[SortBy],
        decoded: &std::collections::BTreeMap<String, tastegeo_datastore_api::Value>,
    ) -> Result<(), StoreError> {
        if self.keep == 0 {
            return Ok(());
        }
        let values = values.ok_or(StoreError::UnsupportedCapability(Capability::Sort))?;
        let keys = sort
            .iter()
            .map(|field| {
                let value = values
                    .get(&field.property)
                    .ok_or(StoreError::InvalidQuery)?;
                let atom = match decoded.get(&field.property) {
                    Some(tastegeo_datastore_api::Value::Int32(value)) => {
                        Atom::Integer(i64::from(*value))
                    }
                    Some(tastegeo_datastore_api::Value::Int64(value)) => Atom::Integer(*value),
                    Some(tastegeo_datastore_api::Value::String(value)) => {
                        Atom::Text(value.encode_utf16().collect())
                    }
                    Some(tastegeo_datastore_api::Value::DateTime(value)) => Atom::Instant(
                        chrono::DateTime::parse_from_rfc3339(value)
                            .map_err(|_| StoreError::InvalidFeature)?
                            .timestamp_millis(),
                    ),
                    _ => Atom::read(value)?,
                };
                Ok((atom, field.direction))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let bytes = std::mem::size_of::<Entry>()
            + keys.capacity() * std::mem::size_of::<(Atom, SortDirection)>()
            + keys
                .iter()
                .map(|(key, _)| match key {
                    Atom::Text(text) => text.capacity() * std::mem::size_of::<u16>(),
                    _ => 0,
                })
                .sum::<usize>();
        let entry = Entry {
            keys,
            record,
            bytes,
        };
        if self.entries.len() == self.keep {
            if self.entries.peek().is_some_and(|worst| entry >= *worst) {
                return Ok(());
            }
            if let Some(worst) = self.entries.pop() {
                self.bytes -= worst.bytes;
            }
        }
        // Include spare heap slots conservatively. Never silently return a
        // partially ordered page on scan or memory exhaustion.
        if self.bytes.saturating_add(bytes).saturating_mul(2) > MAX_SORT_BYTES {
            return Err(StoreError::ScanLimitExceeded);
        }
        self.bytes += bytes;
        self.entries.push(entry);
        Ok(())
    }

    pub(super) fn page(
        mut self,
        offset: u64,
        cancellation: &tokio_util::sync::CancellationToken,
    ) -> Result<Vec<u64>, StoreError> {
        let mut records = Vec::new();
        while let Some(entry) = self.entries.pop() {
            if cancellation.is_cancelled() {
                return Err(StoreError::Cancelled);
            }
            records.push(entry.record);
        }
        records.reverse();
        let skip = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(records.len());
        records.drain(..skip);
        Ok(records)
    }
}
