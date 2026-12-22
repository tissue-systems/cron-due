use std::{fmt, str::FromStr};

use chrono::{DateTime, FixedOffset, LocalResult, NaiveDateTime, Offset, TimeZone, Utc};

/// A validated UTC offset or IANA time zone.
///
/// Parse `UTC`, `Z`, an empty string, or an offset such as `+05:30` or `-0800`.
/// IANA names such as `America/St_Johns` require the default `named-zones` feature.
#[derive(Clone, Copy, Debug)]
pub struct Zone(Kind);

#[derive(Clone, Copy, Debug)]
enum Kind {
    Fixed(FixedOffset),
    #[cfg(feature = "named-zones")]
    Named(chrono_tz::Tz),
}

/// An error returned when parsing a [`Zone`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ZoneError {
    /// The signed offset has invalid syntax or falls outside ±14:00.
    InvalidOffset,
    /// The name contains characters outside the accepted IANA syntax.
    InvalidName,
    /// The time zone database has no entry for this name.
    UnknownName,
    /// This build lacks the named-zones feature.
    DatabaseDisabled,
    /// The trimmed zone name exceeds 64 bytes.
    TooLong,
}

impl fmt::Display for ZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidOffset => "expected a UTC offset such as +0530 or -08:00, up to ±14:00",
            Self::InvalidName => "expected an IANA zone name such as Europe/Berlin",
            Self::UnknownName => "unknown IANA zone",
            Self::DatabaseDisabled => "named zones require the named-zones feature",
            Self::TooLong => "zone exceeds 64 bytes",
        })
    }
}

impl std::error::Error for ZoneError {}

impl From<FixedOffset> for Zone {
    fn from(offset: FixedOffset) -> Self {
        Self(Kind::Fixed(offset))
    }
}

#[cfg(feature = "named-zones")]
impl From<chrono_tz::Tz> for Zone {
    fn from(zone: chrono_tz::Tz) -> Self {
        Self(Kind::Named(zone))
    }
}

impl FromStr for Zone {
    type Err = ZoneError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        if s.is_empty() || s.eq_ignore_ascii_case("utc") || s == "Z" {
            return Ok(Self::from(Utc.fix()));
        }
        if s.len() > 64 {
            return Err(ZoneError::TooLong);
        }
        if s.starts_with(['+', '-']) {
            return parse_offset(s).map(Self::from);
        }
        if !s
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'/' | b'_' | b'-' | b'+'))
        {
            return Err(ZoneError::InvalidName);
        }
        #[cfg(feature = "named-zones")]
        return s
            .parse()
            .map(|zone| Self(Kind::Named(zone)))
            .map_err(|_| ZoneError::UnknownName);
        #[cfg(not(feature = "named-zones"))]
        Err(ZoneError::DatabaseDisabled)
    }
}

fn parse_offset(s: &str) -> Result<FixedOffset, ZoneError> {
    let digits = &s[1..];
    if !digits.is_ascii() || !matches!(digits.len(), 4 | 5) {
        return Err(ZoneError::InvalidOffset);
    }
    let (hours, rest) = digits.split_at(2);
    let minutes = rest.strip_prefix(':').unwrap_or(rest);
    if minutes.len() != 2
        || !hours
            .bytes()
            .chain(minutes.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(ZoneError::InvalidOffset);
    }
    let hours: i32 = hours.parse().map_err(|_| ZoneError::InvalidOffset)?;
    let minutes: i32 = minutes.parse().map_err(|_| ZoneError::InvalidOffset)?;
    let total = hours * 60 + minutes;
    if minutes >= 60 || total > 14 * 60 {
        return Err(ZoneError::InvalidOffset);
    }
    let seconds = if s.starts_with('-') {
        -total * 60
    } else {
        total * 60
    };
    FixedOffset::east_opt(seconds).ok_or(ZoneError::InvalidOffset)
}

impl Zone {
    /// Returns UTC, with no seasonal clock changes.
    #[must_use]
    pub fn utc() -> Self {
        Self::fixed(Utc.fix())
    }

    /// Uses a constant UTC offset throughout the year.
    #[must_use]
    pub fn fixed(offset: FixedOffset) -> Self {
        offset.into()
    }

    // During a fall transition a wall time can refer to two UTC instants.
    pub(crate) fn resolve(self, local: NaiveDateTime) -> LocalResult<DateTime<Utc>> {
        match self.0 {
            Kind::Fixed(zone) => zone.from_local_datetime(&local).map(|t| t.to_utc()),
            #[cfg(feature = "named-zones")]
            Kind::Named(zone) => zone.from_local_datetime(&local).map(|t| t.to_utc()),
        }
    }

    pub(crate) fn offset(self, _at: DateTime<Utc>) -> FixedOffset {
        match self.0 {
            Kind::Fixed(off) => off,
            #[cfg(feature = "named-zones")]
            Kind::Named(z) => _at.with_timezone(&z).offset().fix(),
        }
    }
}

#[cfg(feature = "serde")]
mod serialization {
    use super::*;
    use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};

    impl Serialize for Zone {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            match self.0 {
                #[cfg(feature = "named-zones")]
                Kind::Named(zone) => serializer.serialize_str(zone.name()),
                Kind::Fixed(offset) => {
                    let seconds = offset.local_minus_utc();
                    if seconds % 60 == 0 && seconds.abs() <= 14 * 3600 {
                        serializer.collect_str(&offset)
                    } else {
                        // FixedOffset also allows sub-minute and larger offsets.
                        serializer.collect_str(&format_args!("seconds:{seconds}"))
                    }
                }
            }
        }
    }

    impl<'de> Deserialize<'de> for Zone {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            let text = String::deserialize(deserializer)?;
            if let Some(seconds) = text.strip_prefix("seconds:") {
                return seconds
                    .parse()
                    .ok()
                    .and_then(FixedOffset::east_opt)
                    .map(Zone::fixed)
                    .ok_or_else(|| D::Error::custom(ZoneError::InvalidOffset));
            }
            text.parse().map_err(D::Error::custom)
        }
    }

    #[test]
    fn offsets_round_trip() {
        for seconds in [0, 19800, -123, 86399] {
            let zone = Zone::fixed(FixedOffset::east_opt(seconds).unwrap());
            let json = serde_json::to_string(&zone).unwrap();
            let decoded: Zone = serde_json::from_str(&json).unwrap();
            assert_eq!(
                decoded.offset(DateTime::UNIX_EPOCH).local_minus_utc(),
                seconds
            );
        }
    }
}
