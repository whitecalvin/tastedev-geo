//! DBF Calendar semantics for the pinned GeoServer/GeoTools 2023c timezone profile.
use chrono::{
    DateTime, Datelike, Duration, FixedOffset, LocalResult, NaiveDate, NaiveDateTime, Offset,
    SecondsFormat, TimeZone, Utc,
};
use chrono_tz_2023c::Tz;
use tastegeo_datastore_api::StoreError;

pub(super) type LegacyTransition = (i64, i32, i32);

#[derive(Clone, Copy, Debug)]
pub(super) enum DbfTimezone {
    Fixed(FixedOffset),
    Legacy {
        raw_offset: FixedOffset,
        transitions: &'static [LegacyTransition],
        future: &'static [FutureRule],
    },
    Named {
        zone: Tz,
        raw_offset: FixedOffset,
        future: &'static [FutureRule],
    },
}

impl DbfTimezone {
    /// Invert the pinned calendar at date granularity, including its Gregorian cutover.
    pub(super) fn write_date(self, value: &str) -> Result<NaiveDate, StoreError> {
        let instant = DateTime::parse_from_rfc3339(value)
            .map(|v| v.with_timezone(&Utc))
            .or_else(|_| {
                NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.f").map(|v| v.and_utc())
            })
            .map_err(|_| StoreError::InvalidFeature)?;
        // Before the1582 cutover the supported positive-year calendar differs by at
        // most10 days; timezone/dateline normalization adds at most two more days.
        for delta in -16..=16 {
            let Some(date) = instant
                .date_naive()
                .checked_add_signed(Duration::days(delta))
            else {
                continue;
            };
            if !(1..=9999).contains(&date.year())
                || (date.year() == 1582 && date.month() == 10 && (5..=14).contains(&date.day()))
            {
                continue;
            }
            let Some(next) = date.succ_opt() else {
                continue;
            };
            if next.year() > 9999 {
                continue;
            }
            let encoded = shapefile::dbase::Date::new(
                date.day(),
                date.month(),
                u32::try_from(date.year()).map_err(|_| StoreError::InvalidFeature)?,
            );
            let following = shapefile::dbase::Date::new(
                next.day(),
                next.month(),
                u32::try_from(next.year()).map_err(|_| StoreError::InvalidFeature)?,
            );
            let start = DateTime::parse_from_rfc3339(&self.date(&encoded)?)
                .map_err(|_| StoreError::InvalidFeature)?;
            let end = DateTime::parse_from_rfc3339(&self.date(&following)?)
                .map_err(|_| StoreError::InvalidFeature)?;
            if start <= instant && instant < end {
                return Ok(date);
            }
        }
        Err(StoreError::InvalidFeature)
    }
    pub(super) fn system() -> Result<Self, StoreError> {
        // The pinned JDK ignores POSIX TZ on Windows and reads the host timezone.
        let inherited = if cfg!(windows) {
            None
        } else {
            std::env::var("TZ").ok().filter(|value| !value.is_empty())
        };
        let name = inherited
            .or_else(|| iana_time_zone::get_timezone().ok())
            .ok_or(StoreError::InvalidSchema)?;
        Self::parse(&name)
    }

    pub(super) fn parse(label: &str) -> Result<Self, StoreError> {
        if label.is_empty() || label.len() > 128 || label.chars().any(char::is_control) {
            return Err(StoreError::InvalidSchema);
        }
        if matches!(label, "UTC" | "GMT" | "UT" | "Z") {
            return Ok(Self::Fixed(
                FixedOffset::east_opt(0).ok_or(StoreError::InvalidSchema)?,
            ));
        }
        if let Some(offset) = fixed_offset(label)? {
            return Ok(Self::Fixed(offset));
        }
        let index = super::timezone_offsets::ZONES
            .binary_search_by_key(&label, |value| value.0)
            .map_err(|_| StoreError::InvalidSchema)?;
        let (_, canonical, raw) = super::timezone_offsets::ZONES[index];
        if let Some(offset) = fixed_offset(canonical)? {
            return Ok(Self::Fixed(offset));
        }
        let raw_offset = FixedOffset::east_opt(raw).ok_or(StoreError::InvalidSchema)?;
        let future = super::timezone_rules::RULES
            .binary_search_by_key(&label, |value| value.0)
            .ok()
            .map_or(&[][..], |index| super::timezone_rules::RULES[index].1);
        if let Ok(index) =
            super::timezone_legacy::LEGACY.binary_search_by_key(&label, |value| value.0)
        {
            return Ok(Self::Legacy {
                raw_offset,
                future,
                transitions: super::timezone_legacy::LEGACY[index].1,
            });
        }
        let zone = canonical
            .parse::<Tz>()
            .map_err(|_| StoreError::InvalidSchema)?;
        Ok(Self::Named {
            zone,
            raw_offset,
            future,
        })
    }

    pub(super) fn date(self, date: &shapefile::dbase::Date) -> Result<String, StoreError> {
        let local = calendar_date(date)?
            .and_hms_opt(0, 0, 0)
            .ok_or(StoreError::InvalidFeature)?;
        let instant = match self {
            Self::Fixed(offset) => offset
                .from_local_datetime(&local)
                .single()
                .ok_or(StoreError::InvalidFeature)?
                .with_timezone(&Utc),
            Self::Legacy {
                raw_offset,
                transitions,
                future,
            } => {
                let raw = raw_offset
                    .from_local_datetime(&local)
                    .single()
                    .ok_or(StoreError::InvalidFeature)?
                    .with_timezone(&Utc);
                if raw.timestamp() < -2_208_988_800 {
                    raw
                } else if local.year() >= 2100 {
                    resolve_future(local, raw_offset, future)?
                } else {
                    resolve_legacy(local, transitions)?
                }
            }
            Self::Named {
                zone,
                raw_offset,
                future,
            } => {
                let raw = raw_offset
                    .from_local_datetime(&local)
                    .single()
                    .ok_or(StoreError::InvalidFeature)?
                    .with_timezone(&Utc);
                if raw.timestamp() < -2_208_988_800 {
                    raw
                } else if local.year() >= 2100 {
                    resolve_future(local, zone.offset_from_utc_datetime(&local).fix(), future)?
                } else {
                    resolve_named(zone, local)?.with_timezone(&Utc)
                }
            }
        };
        Ok(format_instant(instant))
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct FutureRule {
    pub month: u32,
    pub day: i32,
    pub weekday: u32,
    pub seconds: u32,
    pub end_of_day: bool,
    pub definition: u8,
    pub standard: i32,
    pub before: i32,
    pub after: i32,
}

impl FutureRule {
    fn transition(self, year: i32) -> Result<i64, StoreError> {
        let first =
            NaiveDate::from_ymd_opt(year, self.month, 1).ok_or(StoreError::InvalidFeature)?;
        let mut date = if self.day < 0 {
            let next = if self.month == 12 {
                NaiveDate::from_ymd_opt(year + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(year, self.month + 1, 1)
            }
            .ok_or(StoreError::InvalidFeature)?;
            next.checked_add_signed(Duration::days(i64::from(self.day)))
                .ok_or(StoreError::InvalidFeature)?
        } else {
            first
                .checked_add_signed(Duration::days(i64::from(self.day) - 1))
                .ok_or(StoreError::InvalidFeature)?
        };
        if self.weekday != 0 {
            let actual = date.weekday().number_from_monday();
            let delta = if self.day < 0 {
                -((i64::from(actual) - i64::from(self.weekday) + 7) % 7)
            } else {
                (i64::from(self.weekday) - i64::from(actual) + 7) % 7
            };
            date = date
                .checked_add_signed(Duration::days(delta))
                .ok_or(StoreError::InvalidFeature)?;
        }
        if self.end_of_day {
            date = date.succ_opt().ok_or(StoreError::InvalidFeature)?;
        }
        let time = date
            .and_hms_opt(0, 0, 0)
            .and_then(|value| value.checked_add_signed(Duration::seconds(i64::from(self.seconds))))
            .ok_or(StoreError::InvalidFeature)?
            .and_utc()
            .timestamp();
        let offset = match self.definition {
            0 => 0,
            1 => self.standard,
            2 => self.before,
            _ => return Err(StoreError::InvalidFeature),
        };
        Ok(time - i64::from(offset))
    }
}

fn future_transitions(
    local: NaiveDateTime,
    rules: &[FutureRule],
) -> Result<Vec<(i64, FutureRule)>, StoreError> {
    if rules.len() > 2 {
        return Err(StoreError::InvalidFeature);
    }
    let mut transitions = Vec::with_capacity(rules.len() * 3);
    for year in local.year() - 1..=local.year() + 1 {
        for &rule in rules {
            transitions.push((rule.transition(year)?, rule));
        }
    }
    transitions.sort_by_key(|value| value.0);
    Ok(transitions)
}

fn resolve_future(
    local: NaiveDateTime,
    raw: FixedOffset,
    rules: &[FutureRule],
) -> Result<DateTime<Utc>, StoreError> {
    if rules.is_empty() {
        return raw
            .from_local_datetime(&local)
            .single()
            .map(|value| value.with_timezone(&Utc))
            .ok_or(StoreError::InvalidFeature);
    }
    let transitions = future_transitions(local, rules)?;
    let wall = local.and_utc().timestamp();
    let mut candidates = Vec::with_capacity(2);
    for &offset in &[rules[0].before, rules[0].after] {
        let instant = wall - i64::from(offset);
        let actual = transitions
            .iter()
            .rev()
            .find(|value| value.0 <= instant)
            .map(|value| value.1.after)
            .ok_or(StoreError::InvalidFeature)?;
        if offset == actual {
            candidates.push(instant);
        }
    }
    let instant = if let Some(instant) = candidates.into_iter().max() {
        instant
    } else {
        let (_, rule) = transitions
            .iter()
            .find(|(instant, rule)| {
                rule.after > rule.before
                    && wall >= instant + i64::from(rule.before)
                    && wall < instant + i64::from(rule.after)
            })
            .ok_or(StoreError::InvalidFeature)?;
        wall - i64::from(rule.before)
    };
    DateTime::from_timestamp(instant, 0).ok_or(StoreError::InvalidFeature)
}

fn resolve_legacy(
    local: NaiveDateTime,
    transitions: &[LegacyTransition],
) -> Result<DateTime<Utc>, StoreError> {
    let &(_, standard, _) = transitions.first().ok_or(StoreError::InvalidFeature)?;
    let alternate = transitions
        .iter()
        .find(|value| value.1 != value.2)
        .map_or(standard, |value| value.2);
    let wall = local.and_utc().timestamp();
    let mut result = None;
    for offset in [standard, alternate] {
        let instant = wall - i64::from(offset);
        let index = transitions.partition_point(|value| value.0 <= instant);
        if index > 0 && transitions[index - 1].2 == offset {
            result = Some(result.map_or(instant, |previous: i64| previous.max(instant)));
        }
    }
    if result.is_none() {
        let index =
            transitions.partition_point(|value| value.0 + i64::from(value.1.min(value.2)) <= wall);
        if index > 0 {
            let (instant, before, after) = transitions[index - 1];
            if after > before
                && wall >= instant + i64::from(before)
                && wall < instant + i64::from(after)
            {
                result = Some(wall - i64::from(before));
            }
        }
    }
    DateTime::from_timestamp(result.ok_or(StoreError::InvalidFeature)?, 0)
        .ok_or(StoreError::InvalidFeature)
}

fn fixed_offset(label: &str) -> Result<Option<FixedOffset>, StoreError> {
    let suffix = label
        .strip_prefix("GMT")
        .or_else(|| label.strip_prefix("UTC"))
        .unwrap_or(label);
    let Some(sign) = suffix
        .as_bytes()
        .first()
        .copied()
        .filter(|b| matches!(b, b'+' | b'-'))
    else {
        return Ok(None);
    };
    if !suffix.is_ascii() {
        return Err(StoreError::InvalidSchema);
    }
    let value = &suffix[1..];
    let (hour, minute) = if let Some((hour, minute)) = value.split_once(':') {
        if !(1..=2).contains(&hour.len()) || minute.len() != 2 {
            return Err(StoreError::InvalidSchema);
        }
        (hour, minute)
    } else if (1..=2).contains(&value.len()) {
        (value, "0")
    } else if value.len() == 4 {
        (&value[..2], &value[2..])
    } else {
        return Err(StoreError::InvalidSchema);
    };
    if !hour.bytes().all(|b| b.is_ascii_digit()) || !minute.bytes().all(|b| b.is_ascii_digit()) {
        return Err(StoreError::InvalidSchema);
    }
    let hour = hour.parse::<i32>().map_err(|_| StoreError::InvalidSchema)?;
    let minute = minute
        .parse::<i32>()
        .map_err(|_| StoreError::InvalidSchema)?;
    if hour > 23 || minute > 59 {
        return Err(StoreError::InvalidSchema);
    }
    let seconds = (hour * 3600 + minute * 60) * if sign == b'-' { -1 } else { 1 };
    FixedOffset::east_opt(seconds)
        .map(Some)
        .ok_or(StoreError::InvalidSchema)
}

fn latest(value: LocalResult<DateTime<Tz>>) -> Option<DateTime<Tz>> {
    match value {
        LocalResult::Single(value) => Some(value),
        LocalResult::Ambiguous(a, b) => Some(a.max(b)),
        LocalResult::None => None,
    }
}

fn offset_near(zone: Tz, local: NaiveDateTime, direction: i64) -> Result<i32, StoreError> {
    let mut missing = 0_i64;
    let mut seconds = 1_i64;
    loop {
        let probe = local
            .checked_add_signed(Duration::seconds(seconds * direction))
            .ok_or(StoreError::InvalidFeature)?;
        if latest(zone.from_local_datetime(&probe)).is_some() {
            break;
        }
        if seconds == 172_800 {
            return Err(StoreError::InvalidFeature);
        }
        missing = seconds;
        seconds = (seconds * 2).min(172_800);
    }
    while seconds - missing > 1 {
        let middle = missing + (seconds - missing) / 2;
        let probe = local
            .checked_add_signed(Duration::seconds(middle * direction))
            .ok_or(StoreError::InvalidFeature)?;
        if latest(zone.from_local_datetime(&probe)).is_some() {
            seconds = middle;
        } else {
            missing = middle;
        }
    }
    let probe = local
        .checked_add_signed(Duration::seconds(seconds * direction))
        .ok_or(StoreError::InvalidFeature)?;
    latest(zone.from_local_datetime(&probe))
        .map(|value| value.offset().fix().local_minus_utc())
        .ok_or(StoreError::InvalidFeature)
}

fn resolve_named(zone: Tz, local: NaiveDateTime) -> Result<DateTime<Tz>, StoreError> {
    if let Some(value) = latest(zone.from_local_datetime(&local)) {
        return Ok(value);
    }
    let before = offset_near(zone, local, -1)?;
    let after = offset_near(zone, local, 1)?;
    let gap = after - before;
    if gap <= 0 {
        return Err(StoreError::InvalidFeature);
    }
    let shifted = local
        .checked_add_signed(Duration::seconds(i64::from(gap)))
        .ok_or(StoreError::InvalidFeature)?;
    latest(zone.from_local_datetime(&shifted)).ok_or(StoreError::InvalidFeature)
}

fn calendar_date(date: &shapefile::dbase::Date) -> Result<NaiveDate, StoreError> {
    let (year, month, day) = (date.year(), date.month(), date.day());
    if year == 0 || year > 9999 || !(1..=12).contains(&month) || day == 0 {
        return Err(StoreError::InvalidFeature);
    }
    let year = i32::try_from(year).map_err(|_| StoreError::InvalidFeature)?;
    if (year, month, day) >= (1582, 10, 15) {
        return NaiveDate::from_ymd_opt(year, month, day).ok_or(StoreError::InvalidFeature);
    }
    let max = match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 => 29,
        2 => 28,
        _ => 31,
    };
    if day > max {
        return Err(StoreError::InvalidFeature);
    }
    let m = i32::try_from(month).map_err(|_| StoreError::InvalidFeature)?;
    let d = i32::try_from(day).map_err(|_| StoreError::InvalidFeature)?;
    let a = (14 - m) / 12;
    let y = year + 4_800 - a;
    let m = m + 12 * a - 3;
    let julian = d + (153 * m + 2) / 5 + 365 * y + y / 4 - 32_083;
    NaiveDate::from_num_days_from_ce_opt(julian - 1_721_425).ok_or(StoreError::InvalidFeature)
}

pub(super) fn binary_datetime(bytes: &[u8]) -> Result<String, StoreError> {
    if bytes.len() != 8 {
        return Err(StoreError::InvalidFeature);
    }
    let day = i64::from(i32::from_le_bytes(
        bytes[..4]
            .try_into()
            .map_err(|_| StoreError::InvalidFeature)?,
    ));
    let millis = i64::from(i32::from_le_bytes(
        bytes[4..]
            .try_into()
            .map_err(|_| StoreError::InvalidFeature)?,
    ));
    if !(0..86_400_000).contains(&millis) {
        return Err(StoreError::InvalidFeature);
    }
    let epoch = (day - 2_440_588)
        .checked_mul(86_400_000)
        .and_then(|v| v.checked_add(millis))
        .ok_or(StoreError::InvalidFeature)?;
    DateTime::from_timestamp_millis(epoch)
        .map(format_instant)
        .ok_or(StoreError::InvalidFeature)
}

fn format_instant(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_calendar_examples_cover_dst_skipped_day_and_gregorian_cutover() {
        for (zone, y, m, d, expected) in [
            ("Asia/Seoul", 2020, 2, 29, "2020-02-28T15:00:00Z"),
            ("UTC", 2020, 2, 29, "2020-02-29T00:00:00Z"),
            ("America/Havana", 2020, 3, 8, "2020-03-08T05:00:00Z"),
            ("America/Havana", 2020, 11, 1, "2020-11-01T05:00:00Z"),
            ("Pacific/Apia", 2011, 12, 30, "2011-12-30T10:00:00Z"),
            ("UTC", 1500, 10, 10, "1500-10-20T00:00:00Z"),
        ] {
            assert_eq!(
                DbfTimezone::parse(zone)
                    .unwrap()
                    .date(&shapefile::dbase::Date::new(d, m, y))
                    .unwrap(),
                expected,
                "{zone}"
            );
        }
    }
    #[test]
    fn calendar_dates_match_pinned_jdk_across_historical_and_future_ranges() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/shapefile/temporal-calendar-2023c.json"
        ))
        .unwrap();
        assert_eq!(fixture["tzdb"], "2023c");
        for case in fixture["cases"].as_array().unwrap() {
            let zone = case[0].as_str().unwrap();
            let year = u32::try_from(case[1].as_u64().unwrap()).unwrap();
            let month = u32::try_from(case[2].as_u64().unwrap()).unwrap();
            let day = u32::try_from(case[3].as_u64().unwrap()).unwrap();
            assert_eq!(
                DbfTimezone::parse(zone)
                    .unwrap()
                    .date(&shapefile::dbase::Date::new(day, month, year))
                    .unwrap(),
                case[4].as_str().unwrap(),
                "{zone} {year}-{month}-{day}"
            );
        }
    }

    #[test]
    #[cfg(windows)]
    fn system_timezone_uses_windows_host_configuration() {
        let host = iana_time_zone::get_timezone().unwrap();
        let date = shapefile::dbase::Date::new(29, 2, 2020);
        assert_eq!(
            DbfTimezone::system().unwrap().date(&date).unwrap(),
            DbfTimezone::parse(&host).unwrap().date(&date).unwrap()
        );
    }

    #[test]
    fn every_pinned_java_timezone_identifier_is_accepted() {
        for &(label, _, _) in super::super::timezone_offsets::ZONES {
            assert!(DbfTimezone::parse(label).is_ok(), "{label}");
        }
        for (label, expected) in [
            ("SystemV/EST5EDT", "2020-06-01T04:00:00Z"),
            ("SystemV/AST4", "2020-06-01T04:00:00Z"),
        ] {
            assert_eq!(
                DbfTimezone::parse(label)
                    .unwrap()
                    .date(&shapefile::dbase::Date::new(1, 6, 2020))
                    .unwrap(),
                expected
            );
        }
    }

    #[test]
    fn fixed_offsets_aliases_and_invalid_settings_are_explicit() {
        for label in ["GMT+9", "GMT+0900", "GMT+09:00", "JST"] {
            assert_eq!(
                DbfTimezone::parse(label)
                    .unwrap()
                    .date(&shapefile::dbase::Date::new(29, 2, 2020))
                    .unwrap(),
                "2020-02-28T15:00:00Z"
            );
        }
        for label in ["", "unknown", "GMT+24:00", "GMT+09:60", "GMT+０９:00"] {
            assert!(DbfTimezone::parse(label).is_err(), "{label}");
        }
    }
    #[test]
    fn datetime_binary_preserves_milliseconds_without_timezone_shift() {
        let mut bytes = 2_440_588_i32.to_le_bytes().to_vec();
        bytes.extend_from_slice(&123_i32.to_le_bytes());
        assert_eq!(binary_datetime(&bytes).unwrap(), "1970-01-01T00:00:00.123Z");
        bytes[4..].copy_from_slice(&86_400_000_i32.to_le_bytes());
        assert!(binary_datetime(&bytes).is_err());
    }
}
