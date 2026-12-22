use chrono::{Datelike, LocalResult, NaiveDate};

use crate::{steady_offset, Schedule, Zone};

/// A valid schedule that may surprise its author.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Warning {
    /// No runs in these months during the sample, numbered from January (1).
    SkippedMonths(Vec<u32>),
    /// The gap across the hour boundary differs from the regular minute step.
    UnevenMinutes,
    /// The day of month and weekday are alternatives.
    EitherDay,
    /// A scheduled wall time falls in a clock gap.
    SkippedTime,
    /// A scheduled wall time occurs twice.
    RepeatedTime,
}

impl Schedule {
    /// Checks the calendar fields and samples local clock changes in 2026–2035.
    /// Clock warnings describe wall times before cron adjusts the runs.
    #[must_use]
    pub fn warnings(&self, zone: Zone) -> Vec<Warning> {
        let mut warnings = vec![];
        if !self.match_both_days {
            warnings.push(Warning::EitherDay);
        }
        let mut minutes = self.minutes.iter();
        if let (Some(first), Some(second)) = (minutes.next(), minutes.next()) {
            let step = second - first;
            let mut last = second;
            let regular = minutes.all(|m| {
                let gap = m - last;
                last = m;
                gap == step
            });
            if regular
                && self.hours.iter().any(|h| self.hours.contains((h + 1) % 24))
                && 60 + first - last != step
            {
                warnings.push(Warning::UnevenMinutes);
            }
        }

        let mut seen = [false; 13];
        let mut gap = false;
        let mut fold = false;
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        for day in start.iter_days().take_while(|day| day.year() < 2036) {
            if !self.matches_date(day) {
                continue;
            }
            seen[day.month() as usize] = true;
            if gap && fold || steady_offset(zone, day).is_some() {
                continue;
            }
            for second in self.seconds_of_day(0..=23) {
                let time = day
                    .and_hms_opt(second / 3600, second / 60 % 60, second % 60)
                    .unwrap();
                match zone.resolve(time) {
                    LocalResult::None => gap = true,
                    LocalResult::Ambiguous(..) => fold = true,
                    LocalResult::Single(_) => {}
                }
                if gap && fold {
                    break;
                }
            }
        }
        let skipped: Vec<_> = self.months.iter().filter(|&m| !seen[m as usize]).collect();
        if !skipped.is_empty() {
            warnings.push(Warning::SkippedMonths(skipped));
        }
        if gap {
            warnings.push(Warning::SkippedTime);
        }
        if fold {
            warnings.push(Warning::RepeatedTime);
        }
        warnings
    }
}

#[test]
fn calendar_warnings() {
    let warnings = |expr: &str| expr.parse::<Schedule>().unwrap().warnings(Zone::utc());
    assert_eq!(
        warnings("0 0 31 * *"),
        [Warning::SkippedMonths(vec![2, 4, 6, 9, 11])]
    );
    assert_eq!(warnings("*/7 * * * *"), [Warning::UnevenMinutes]);
    assert_eq!(warnings("0 9 1 * mon"), [Warning::EitherDay]);
    assert!(warnings("*/15 * * * *").is_empty());
}

#[cfg(feature = "named-zones")]
#[test]
fn local_clock_warnings() {
    let zone = "America/New_York".parse().unwrap();
    let warnings = |expr: &str| expr.parse::<Schedule>().unwrap().warnings(zone);
    assert_eq!(warnings("30 2 * * *"), [Warning::SkippedTime]);
    assert_eq!(warnings("30 1 * * *"), [Warning::RepeatedTime]);
}
