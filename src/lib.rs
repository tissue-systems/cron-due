//! Check whether a cron job is overdue with [`Schedule::check`]. Pass its last
//! success or creation time. [`Status::Overdue`] reports the first missed run
//! and the total number due. Use [`Schedule::runs_between`] for the history.
//!
//! A run at the reference time counts for [`Schedule::last_due`].
//! [`Schedule::next_due`] skips it.
//!
//! ```
//! use cron_due::{Schedule, Zone};
//!
//! let job: Schedule = "*/5 * * * *".parse()?;
//! let zone: Zone = "UTC".parse()?;
//! let start = "2026-03-08T07:00:00Z".parse()?;
//!
//! assert_eq!(job.last_due(zone, start), Some(start));
//! assert_eq!(job.next_due(zone, start), Some("2026-03-08T07:05:00Z".parse()?));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod calendar;
mod field;
mod monitor;
#[cfg(feature = "serde")]
mod serialization;
#[cfg(feature = "jiff")]
mod timestamps;
mod warnings;
mod zone;

use std::{cmp::Ordering, fmt, str::FromStr};

use chrono::{DateTime, Datelike, Duration, FixedOffset, LocalResult, NaiveDate, Timelike, Utc};

use field::{expand_field, CronField, Values, MAX_FIELD_LEN, MAX_SCHEDULE_LEN, MONTH_NAMES};
pub use monitor::Status;
pub use warnings::Warning;
pub use zone::{Zone, ZoneError};

const DAY_NAMES: &[(&str, u32)] = &[
    ("sun", 0),
    ("sunday", 0),
    ("mon", 1),
    ("monday", 1),
    ("tue", 2),
    ("tues", 2),
    ("tuesday", 2),
    ("wed", 3),
    ("wednesday", 3),
    ("thu", 4),
    ("thurs", 4),
    ("thursday", 4),
    ("fri", 5),
    ("friday", 5),
    ("sat", 6),
    ("saturday", 6),
];

const FIELDS: [CronField; 5] = [
    CronField {
        name: "minute",
        min: 0,
        max: 59,
        names: &[],
        any: false,
        hint: "",
    },
    CronField {
        name: "hour",
        min: 0,
        max: 23,
        names: &[],
        any: false,
        hint: "",
    },
    CronField {
        name: "day-of-month",
        min: 1,
        max: 31,
        names: &[],
        any: true,
        hint: "",
    },
    CronField {
        name: "month",
        min: 1,
        max: 12,
        names: MONTH_NAMES,
        any: false,
        hint: "",
    },
    CronField {
        name: "day-of-week",
        min: 0,
        max: 7,
        names: DAY_NAMES,
        any: true,
        hint: " (Sunday is 0 or 7, so Monday is 1 and Saturday is 6)",
    },
];

// February 29 can be eight years apart across a century such as 2100.
const MAX_SEARCH_DAYS: usize = 3_000;

/// An opaque error returned when parsing a [`Schedule`].
///
/// The message identifies the field when possible. Its wording can change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ParseError {}

/// A cron expression with optional leading seconds. Sunday is 0 or 7.
///
/// Formatting preserves the field spelling and normalizes whitespace.
/// Equality compares the expanded fields and the day and clock-change rules.
#[derive(Debug, Clone)]
pub struct Schedule {
    // Keep the spelling for Display. Expanding stars into lists can change
    // both the day rule and the treatment of clock changes.
    expression: Box<str>,
    seconds: Values,
    rules: calendar::MonthRules,
    minutes: Values,
    hours: Values,
    days_of_month: Values,
    months: Values,
    days_of_week: Values,
    // A leading star changes how cron combines the two day fields.
    // For example, `1-7 * */7` selects the first Sunday of each month.
    match_both_days: bool,
    // Cron handles skipped and repeated minutes differently for fixed times.
    fixed_time: bool,
}

impl fmt::Display for Schedule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.expression)
    }
}

// Aliases such as Sunday, 0 and 7 describe the same schedule.
impl PartialEq for Schedule {
    fn eq(&self, other: &Self) -> bool {
        self.seconds == other.seconds
            && self.rules == other.rules
            && self.minutes == other.minutes
            && self.hours == other.hours
            && self.days_of_month == other.days_of_month
            && self.months == other.months
            && self.days_of_week == other.days_of_week
            && self.match_both_days == other.match_both_days
            && self.fixed_time == other.fixed_time
    }
}

impl Eq for Schedule {}

impl std::hash::Hash for Schedule {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.seconds.hash(state);
        self.rules.hash(state);
        self.minutes.hash(state);
        self.hours.hash(state);
        self.days_of_month.hash(state);
        self.months.hash(state);
        self.days_of_week.hash(state);
        self.match_both_days.hash(state);
        self.fixed_time.hash(state);
    }
}

fn is_wildcard(spec: &str) -> bool {
    spec.starts_with('*') || spec == "?"
}

impl FromStr for Schedule {
    type Err = ParseError;

    fn from_str(expr: &str) -> Result<Self, Self::Err> {
        if expr.len() > MAX_SCHEDULE_LEN {
            return Err(ParseError(format!(
                "schedule exceeds {MAX_SCHEDULE_LEN} bytes"
            )));
        }
        let invalid = |why: String| ParseError(format!("invalid schedule {expr:?}: {why}"));
        let source = expr.split_whitespace().collect::<Vec<_>>().join(" ");
        let expr = match source.as_str() {
            "@hourly" => "0 * * * *",
            "@daily" | "@midnight" => "0 0 * * *",
            "@weekly" => "0 0 * * 0",
            "@monthly" => "0 0 1 * *",
            "@yearly" | "@annually" => "0 0 1 1 *",
            "@reboot" => {
                return Err(invalid(
                    "@reboot depends on a system restart and has no calendar due time".into(),
                ))
            }
            _ => expr,
        };
        if let Some(c) = expr.chars().find(|c| {
            !(c.is_ascii_alphanumeric()
                || c.is_ascii_whitespace()
                || matches!(c, '*' | '-' | '/' | ',' | '?' | '#'))
        }) {
            return Err(invalid(format!("unexpected character {c:?}")));
        }

        let fields: Vec<_> = expr.split_whitespace().collect();
        let (second, rest) = match fields.as_slice() {
            [second, rest @ ..] if rest.len() == 5 => (*second, rest),
            rest => ("0", rest),
        };
        let [minute, hour, day, month, weekday] = rest else {
            return Err(invalid(format!(
                "expected 5 or 6 fields, got {}",
                fields.len()
            )));
        };

        let expand = |spec: &str, field: &CronField| {
            if spec.len() > MAX_FIELD_LEN {
                return Err(invalid(format!(
                    "{} field exceeds {MAX_FIELD_LEN} bytes",
                    field.name
                )));
            }
            expand_field(spec, field)
                .map_err(|why| invalid(format!("{} field {spec:?}: {why}", field.name)))
        };

        let seconds = expand(
            second,
            &CronField {
                name: "second",
                ..FIELDS[0]
            },
        )?;
        let mut rules = calendar::MonthRules::default();
        let minutes = expand(minute, &FIELDS[0])?;
        let hours = expand(hour, &FIELDS[1])?;
        let days_of_month = rules
            .parse(day, &FIELDS[2], false)
            .map_err(|why| invalid(format!("day-of-month field {day:?}: {why}")))?;
        let months = expand(month, &FIELDS[3])?;
        let mut days_of_week = rules
            .parse(weekday, &FIELDS[4], true)
            .map_err(|why| invalid(format!("day-of-week field {weekday:?}: {why}")))?;

        days_of_week.fold_sunday();

        // February can have 29 days.
        let days_in = |month: u32| match month {
            2 => 29,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        let match_both_days = is_wildcard(day) || is_wildcard(weekday);
        // February 30 alone is impossible, but `30 feb mon` still runs on Mondays.
        if match_both_days
            && !rules.includes_month_end()
            && !months
                .iter()
                .any(|m| days_of_month.iter().any(|d| d <= days_in(m)))
        {
            return Err(invalid(
                "the selected months have none of those dates, so the job would never fire".into(),
            ));
        }

        let fixed_time = fields.len() == 5 && !minute.starts_with('*') && !hour.starts_with('*');
        Ok(Schedule {
            expression: source.into_boxed_str(),
            rules,
            seconds,
            minutes,
            hours,
            days_of_month,
            months,
            days_of_week,
            match_both_days,
            fixed_time,
        })
    }
}

impl Schedule {
    /// Returns the last run at or before `at` in the given zone.
    ///
    /// The search covers 3,000 local dates, including the following date.
    /// It returns `None` if no run is found or Chrono's date limit is reached.
    #[must_use]
    pub fn last_due(&self, zone: Zone, at: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let date = at.naive_utc().checked_add_offset(zone.offset(at))?.date();
        // The clock can pass midnight and then return to the preceding date.
        let start = date.succ_opt().unwrap_or(date);
        std::iter::successors(Some(start), |day| day.pred_opt())
            .take(MAX_SEARCH_DAYS)
            .filter(|&day| self.matches_date(day))
            .find_map(|day| {
                let Some(offset) = steady_offset(zone, day) else {
                    return self
                        .runs_on_transition_day(zone, day)
                        .into_iter()
                        .rev()
                        .find(|&t| t <= at);
                };
                let local = at.naive_utc().checked_add_offset(offset)?;
                let cutoff = match day.cmp(&local.date()) {
                    Ordering::Less => 86_399,
                    Ordering::Equal => local.time().num_seconds_from_midnight(),
                    Ordering::Greater => return None,
                };
                let second = self
                    .seconds_of_day(0..=cutoff / 3600)
                    .rfind(|&m| m <= cutoff)?;
                at_offset(day, second, offset)
            })
    }

    /// Returns the first run strictly after `at` in the given zone.
    ///
    /// The search covers 3,000 local dates, including the preceding date.
    /// It returns `None` if it finds no run or reaches Chrono's date limit.
    #[must_use]
    pub fn next_due(&self, zone: Zone, at: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let date = at.naive_utc().checked_add_offset(zone.offset(at))?.date();
        // A clock change can move the next run across midnight.
        let start = date.pred_opt().unwrap_or(date);
        std::iter::successors(Some(start), |day| day.succ_opt())
            .take(MAX_SEARCH_DAYS)
            .filter(|&day| self.matches_date(day))
            .find_map(|day| {
                let Some(offset) = steady_offset(zone, day) else {
                    return self
                        .runs_on_transition_day(zone, day)
                        .into_iter()
                        .find(|&t| t > at);
                };
                let local = at.naive_utc().checked_add_offset(offset)?;
                let floor = match day.cmp(&local.date()) {
                    Ordering::Less => return None,
                    Ordering::Equal => local.time().num_seconds_from_midnight() + 1,
                    Ordering::Greater => 0,
                };
                let second = self
                    .seconds_of_day(floor / 3600..=23)
                    .find(|&m| m >= floor)?;
                at_offset(day, second, offset)
            })
    }

    fn seconds_of_day(
        &self,
        hours: std::ops::RangeInclusive<u32>,
    ) -> impl DoubleEndedIterator<Item = u32> + '_ {
        self.hours
            .iter()
            .filter(move |hour| hours.contains(hour))
            .flat_map(|hour| {
                self.minutes
                    .iter()
                    .map(move |minute| hour * 3600 + minute * 60)
            })
            .flat_map(|base| self.seconds.iter().map(move |second| base + second))
    }

    fn matches_date(&self, day: NaiveDate) -> bool {
        if !self.months.contains(day.month()) {
            return false;
        }
        let date = self.days_of_month.contains(day.day()) || self.rules.matches_day(day);
        let weekday = self
            .days_of_week
            .contains(day.weekday().num_days_from_sunday())
            || self.rules.matches_weekday(day);
        if self.match_both_days {
            date && weekday
        } else {
            date || weekday
        }
    }

    fn runs_on_transition_day(&self, zone: Zone, day: NaiveDate) -> Vec<DateTime<Utc>> {
        let mut runs = Vec::new();
        self.collect_runs(zone, day, &mut runs);

        // If the clock crossed midnight twice, runs on adjacent dates can
        // interleave. Compare UTC instants before choosing either boundary.
        let repeated_midnight = |date: NaiveDate| {
            matches!(
                zone.resolve(date.and_time(chrono::NaiveTime::MIN)),
                LocalResult::Ambiguous(..)
            )
        };
        if repeated_midnight(day) {
            if let Some(prev) = day.pred_opt().filter(|&d| self.matches_date(d)) {
                self.collect_runs(zone, prev, &mut runs);
            }
        }
        if let Some(next) = day
            .succ_opt()
            .filter(|&d| repeated_midnight(d) && self.matches_date(d))
        {
            self.collect_runs(zone, next, &mut runs);
        }
        runs.sort_unstable();
        runs.dedup();
        runs
    }

    fn collect_runs(&self, zone: Zone, day: NaiveDate, runs: &mut Vec<DateTime<Utc>>) {
        for second in self.seconds_of_day(0..=23) {
            let Some(local) = day.and_hms_opt(second / 3600, second / 60 % 60, second % 60) else {
                continue;
            };
            match zone.resolve(local) {
                LocalResult::Single(t) => runs.push(t),
                LocalResult::Ambiguous(first, second) => {
                    runs.push(first);
                    if !self.fixed_time {
                        runs.push(second);
                    }
                }
                LocalResult::None if self.fixed_time => {
                    // A fixed job in a gap runs at the first valid minute after it.
                    let next = (1..=24 * 60).find_map(|n| {
                        let candidate = local.checked_add_signed(Duration::minutes(n))?;
                        zone.resolve(candidate).earliest()
                    });
                    runs.extend(next);
                }
                LocalResult::None => {}
            }
        }
    }
}

fn at_offset(day: NaiveDate, second: u32, offset: FixedOffset) -> Option<DateTime<Utc>> {
    let local = day.and_hms_opt(second / 3600, second / 60 % 60, second % 60)?;
    Some(local.checked_sub_offset(offset)?.and_utc())
}

// The extra 15 hours on each side cover the UTC offsets of all supported
// zones. Near a transition we resolve each scheduled minute separately.
fn steady_offset(tz: Zone, day: NaiveDate) -> Option<FixedOffset> {
    let midnight = day.and_hms_opt(0, 0, 0)?.and_utc();
    let first = tz.offset(midnight.checked_sub_signed(Duration::hours(15))?);
    let last = tz.offset(midnight.checked_add_signed(Duration::hours(24 + 15))?);
    (first == last).then_some(first)
}

#[cfg(test)]
mod tests;
