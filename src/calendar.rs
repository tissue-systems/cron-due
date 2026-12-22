use chrono::{Datelike, Days, NaiveDate, Weekday};

use crate::field::{expand_field, CronField, Values, MAX_FIELD_LEN};

/// Rules that depend on the length of a particular month.
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub(crate) struct MonthRules {
    last: bool,
    last_weekday: bool,
    // Index zero means the last occurrence, 1..=5 the nth occurrence.
    weekdays: [Values; 6],
}

impl MonthRules {
    pub(crate) fn parse(
        &mut self,
        spec: &str,
        field: &CronField,
        weekday: bool,
    ) -> Result<Values, String> {
        if spec.len() > MAX_FIELD_LEN {
            return Err(format!("field exceeds {MAX_FIELD_LEN} bytes"));
        }
        let mut values = Values::default();
        for item in spec.split(',') {
            if weekday {
                if let Some(day) = item.strip_suffix(['L', 'l']) {
                    if !day.bytes().all(|b| b.is_ascii_digit()) {
                        return Err("use a weekday number before L".into());
                    }
                    self.weekdays[0].insert_weekday(day, field)?;
                    continue;
                }
                if let Some((day, nth)) = item.split_once('#') {
                    let n = nth
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=5).contains(n))
                        .ok_or("weekday occurrence must be between 1 and 5")?;
                    self.weekdays[n].insert_weekday(day, field)?;
                    continue;
                }
            } else {
                let (base, step) = item.split_once('/').unwrap_or((item, "1"));
                if base.eq_ignore_ascii_case("L") || base.eq_ignore_ascii_case("LW") {
                    // Stepping a singleton still selects that one date.
                    if step.parse::<u32>().unwrap_or(0) == 0 {
                        return Err("expected a positive step".into());
                    }
                    self.last |= base.len() == 1;
                    self.last_weekday |= base.len() == 2;
                    continue;
                }
            }
            values.extend(expand_field(item, field)?);
        }
        Ok(values)
    }

    pub(crate) fn includes_month_end(&self) -> bool {
        self.last || self.last_weekday
    }

    pub(crate) fn matches_day(&self, day: NaiveDate) -> bool {
        let crosses_month = |n| {
            day.checked_add_days(Days::new(n))
                .is_none_or(|d| d.month() != day.month())
        };
        self.last && crosses_month(1)
            || self.last_weekday
                && match day.weekday() {
                    Weekday::Sat | Weekday::Sun => false,
                    Weekday::Fri => crosses_month(3),
                    _ => crosses_month(1),
                }
    }

    pub(crate) fn matches_weekday(&self, day: NaiveDate) -> bool {
        let weekday = day.weekday().num_days_from_sunday();
        self.weekdays[(day.day0() / 7 + 1) as usize].contains(weekday)
            || self.weekdays[0].contains(weekday)
                && day
                    .checked_add_days(Days::new(7))
                    .is_none_or(|d| d.month() != day.month())
    }
}
