//! `GeoServer` `ImageMosaic` time and elevation read from granule file names.
//!
//! Like `GeoServer`'s indexer, `indexer.properties` names the `TimeAttribute` and
//! `ElevationAttribute` and the `PropertyCollectors` that fill them, for example
//! `TimestampFileNameExtractorSPI[timeregex](ingestion)`; `timeregex.properties` then holds
//! `regex=[0-9]{8}T[0-9]{6}` and optionally `format=yyyyMMdd'T'HHmmss`.

use std::fs;
use std::path::Path;

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use regex::Regex;
use tastegeo_datastore_api::StoreError;

const MAX_PROPERTIES_BYTES: u64 = 64 * 1024;

pub(crate) struct Extractor {
    regex: Regex,
    /// Capture group holding the value (1 when a look-behind prefix was rewritten).
    group: usize,
    /// A `chrono` format converted from the Java `format=` pattern.
    format: Option<String>,
}

pub(crate) struct MosaicIndexer {
    pub time: Option<Extractor>,
    pub elevation: Option<Extractor>,
}

/// `key=value` lines of a Java properties file (comments, `:` separators and escapes handled).
fn properties(path: &Path) -> Result<Vec<(String, String)>, StoreError> {
    let metadata = fs::metadata(path).map_err(|_| StoreError::Backend)?;
    if metadata.len() > MAX_PROPERTIES_BYTES {
        return Err(StoreError::InvalidSchema);
    }
    let text = fs::read_to_string(path).map_err(|_| StoreError::Backend)?;
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let split = line
            .char_indices()
            .scan(false, |escaped, (index, character)| {
                let found = !*escaped && (character == '=' || character == ':');
                *escaped = !*escaped && character == '\\';
                Some((index, found))
            })
            .find_map(|(index, found)| found.then_some(index));
        let (key, value) = match split {
            Some(index) => (&line[..index], &line[index + 1..]),
            None => (line, ""),
        };
        out.push((unescape(key.trim()), unescape(value.trim())));
    }
    Ok(out)
}

/// Java properties escapes: `\t`, `\n`, `\r`, otherwise the escaped character itself.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match characters.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn value<'a>(entries: &'a [(String, String)], key: &str) -> Option<&'a str> {
    entries
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.as_str())
}

/// A Java `SimpleDateFormat` pattern as a `chrono` format.
fn java_format(pattern: &str) -> String {
    let mut out = String::new();
    let characters = pattern.chars().collect::<Vec<_>>();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character == '\'' {
            index += 1;
            while index < characters.len() && characters[index] != '\'' {
                out.push(characters[index]);
                index += 1;
            }
            index += 1;
            continue;
        }
        let run = characters[index..]
            .iter()
            .take_while(|other| **other == character)
            .count();
        let token = match (character, run) {
            ('y', 2) => Some("%y"),
            ('y', _) => Some("%Y"),
            ('M', _) => Some("%m"),
            ('d', _) => Some("%d"),
            ('H', _) => Some("%H"),
            ('m', _) => Some("%M"),
            ('s', _) => Some("%S"),
            ('S', _) => Some("%3f"),
            _ => None,
        };
        match token {
            Some(token) => out.push_str(token),
            None => out.extend(std::iter::repeat_n(character, run)),
        }
        index += run;
    }
    out
}

/// A regex without the `(?<=prefix)` look-behind the `regex` crate lacks: the prefix is matched
/// and the rest captured.
fn compile(pattern: &str) -> Result<(Regex, usize), StoreError> {
    if let Some(rest) = pattern.strip_prefix("(?<=") {
        let mut depth = 1usize;
        for (index, character) in rest.char_indices() {
            match character {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        let rewritten = format!("(?:{})({})", &rest[..index], &rest[index + 1..]);
                        return Regex::new(&rewritten)
                            .map(|regex| (regex, 1))
                            .map_err(|_| StoreError::InvalidSchema);
                    }
                }
                _ => {}
            }
        }
        return Err(StoreError::InvalidSchema);
    }
    Regex::new(pattern)
        .map(|regex| (regex, 0))
        .map_err(|_| StoreError::InvalidSchema)
}

fn extractor(directory: &Path, file: &str) -> Result<Extractor, StoreError> {
    if file.is_empty() || file.contains(['/', '\\']) || file.contains("..") {
        return Err(StoreError::InvalidSchema);
    }
    let entries = properties(&directory.join(format!("{file}.properties")))?;
    let mut pattern = value(&entries, "regex")
        .ok_or(StoreError::InvalidSchema)?
        .to_owned();
    let mut format = value(&entries, "format").map(java_format);
    // `regex=...,format=...` on one line.
    if let Some(index) = pattern.find(",format=") {
        format = Some(java_format(&pattern[index + ",format=".len()..]));
        pattern.truncate(index);
    }
    let (regex, group) = compile(&pattern)?;
    Ok(Extractor {
        regex,
        group,
        format,
    })
}

/// The mosaic's indexer, or `None` when the directory has no `indexer.properties` with a time or
/// elevation attribute.
pub(crate) fn read_indexer(directory: &Path) -> Result<Option<MosaicIndexer>, StoreError> {
    let path = directory.join("indexer.properties");
    if !path.is_file() {
        return Ok(None);
    }
    let entries = properties(&path)?;
    // `TimeAttribute=start;end` names a range; the start is used.
    let attribute = |key: &str| {
        value(&entries, key)
            .and_then(|text| text.split(';').next())
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    let time_attribute = attribute("TimeAttribute");
    let elevation_attribute = attribute("ElevationAttribute");
    if time_attribute.is_none() && elevation_attribute.is_none() {
        return Ok(None);
    }
    let collectors = value(&entries, "PropertyCollectors").unwrap_or_default();
    let mut indexer = MosaicIndexer {
        time: None,
        elevation: None,
    };
    for collector in collectors
        .split(',')
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        // Name[regexfile](attribute)
        let (Some(open), Some(close), Some(paren)) = (
            collector.find('['),
            collector.find(']'),
            collector.find('('),
        ) else {
            continue;
        };
        if close < open || paren < close {
            continue;
        }
        let file = &collector[open + 1..close];
        let target = collector[paren + 1..].trim_end_matches(')').trim();
        if time_attribute
            .as_deref()
            .is_some_and(|attribute| attribute.eq_ignore_ascii_case(target))
        {
            indexer.time = Some(extractor(directory, file)?);
        } else if elevation_attribute
            .as_deref()
            .is_some_and(|attribute| attribute.eq_ignore_ascii_case(target))
        {
            indexer.elevation = Some(extractor(directory, file)?);
        }
    }
    if indexer.time.is_none() && indexer.elevation.is_none() {
        return Ok(None);
    }
    Ok(Some(indexer))
}

impl Extractor {
    fn find<'a>(&self, file_name: &'a str) -> Option<&'a str> {
        self.regex
            .captures(file_name)?
            .get(self.group)
            .map(|found| found.as_str())
    }

    pub fn time(&self, file_name: &str) -> Option<DateTime<Utc>> {
        parse_instant(self.find(file_name)?, self.format.as_deref())
    }

    pub fn elevation(&self, file_name: &str) -> Option<f64> {
        self.find(file_name)?
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
    }
}

/// An instant written by `format`, or in one of the usual ISO 8601 and compact forms.
pub(crate) fn parse_instant(text: &str, format: Option<&str>) -> Option<DateTime<Utc>> {
    let text = text.trim();
    let formats: Vec<&str> = match format {
        Some(format) => vec![format],
        None => vec![
            "%Y-%m-%dT%H:%M:%S%.fZ",
            "%Y-%m-%dT%H:%M:%SZ",
            "%Y-%m-%dT%H:%M:%S%.f",
            "%Y-%m-%dT%H:%M:%S",
            "%Y-%m-%dT%H:%MZ",
            "%Y-%m-%dT%H:%M",
            "%Y%m%dT%H%M%S%.fZ",
            "%Y%m%dT%H%M%SZ",
            "%Y%m%dT%H%M%S",
            "%Y%m%d%H%M%S",
            "%Y%m%d%H%M",
        ],
    };
    for format in &formats {
        if let Ok(value) = NaiveDateTime::parse_from_str(text, format) {
            return Some(value.and_utc());
        }
        if let Ok(value) = NaiveDate::parse_from_str(text, format) {
            return value.and_hms_opt(0, 0, 0).map(|value| value.and_utc());
        }
    }
    if format.is_none() {
        for date_format in ["%Y-%m-%d", "%Y%m%d", "%Y-%m-%dZ"] {
            if let Ok(value) = NaiveDate::parse_from_str(text, date_format) {
                return value.and_hms_opt(0, 0, 0).map(|value| value.and_utc());
            }
        }
        // A year, or a year and month.
        let digits = text.replace('-', "");
        let padded = match digits.len() {
            4 => Some(format!("{digits}0101")),
            6 => Some(format!("{digits}01")),
            _ => None,
        };
        if let Some(padded) = padded
            && digits.chars().all(|character| character.is_ascii_digit())
            && let Ok(value) = NaiveDate::parse_from_str(&padded, "%Y%m%d")
        {
            return value.and_hms_opt(0, 0, 0).map(|value| value.and_utc());
        }
    }
    None
}

/// `GeoServer`'s ISO 8601 form of an instant, `2008-10-31T00:00:00.000Z`.
pub(crate) fn format_instant(instant: DateTime<Utc>) -> String {
    instant.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}
