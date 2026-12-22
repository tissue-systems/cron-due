use chrono::{DateTime, Duration, NaiveDate, Timelike, Utc};

use crate::{steady_offset, Schedule, Zone};

/// The state of a job at the time of a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The next run has not passed yet.
    OnTime {
        /// The first run after the reference time.
        next_due: DateTime<Utc>,
    },
    /// The first unanswered run is still within its grace period.
    Late {
        /// When that run was due.
        due: DateTime<Utc>,
    },
    /// The grace period for the first unanswered run has elapsed.
    Overdue {
        /// When the job first failed to report.
        first_missed: DateTime<Utc>,
        /// Scheduled runs since the reference time, including the first missed run.
        missed: u64,
    },
}

impl Schedule {
    /// Checks the first run after `reference`. Pass the last success, or the
    /// creation time for a job that has never reported.
    ///
    /// At the due instant the job is still on time. It becomes overdue only
    /// after the full grace period. Negative grace counts as zero. The count
    /// includes every run due through `checked_at`, even if a later run is
    /// still inside its own grace period.
    ///
    /// Returns `None` if [`Self::next_due`] cannot find a run.
    #[must_use]
    pub fn check(
        &self,
        zone: Zone,
        reference: DateTime<Utc>,
        checked_at: DateTime<Utc>,
        grace: Duration,
    ) -> Option<Status> {
        let due = self.next_due(zone, reference)?;
        if checked_at <= due {
            return Some(Status::OnTime { next_due: due });
        }
        if checked_at - due <= grace {
            return Some(Status::Late { due });
        }
        let missed = 1 + self.count_after(zone, due, checked_at);
        Some(Status::Overdue {
            first_missed: due,
            missed,
        })
    }

    /// Iterates over runs in `(from, to]` in UTC order. Use `.rev()` for
    /// newest first. Empty and reversed windows yield no runs.
    ///
    /// Each UTC day is evaluated on demand. A clock change can put runs from
    /// different local dates in the same UTC day.
    pub fn runs_between(
        &self,
        zone: Zone,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> impl DoubleEndedIterator<Item = DateTime<Utc>> + '_ {
        let start = from.date_naive();
        let days = (to.date_naive() - start).num_days();
        (0..=days)
            .flat_map(move |n| self.runs_on_utc_date(zone, start + Duration::days(n)))
            .filter(move |&run| from < run && run <= to)
    }

    fn runs_on_utc_date(&self, zone: Zone, day: NaiveDate) -> Vec<DateTime<Utc>> {
        let mut runs = Vec::new();
        for local in [day.pred_opt(), Some(day), day.succ_opt()]
            .into_iter()
            .flatten()
        {
            if self.matches_date(local) {
                self.collect_runs(zone, local, &mut runs);
            }
        }
        runs.retain(|t| t.date_naive() == day);
        runs.sort_unstable();
        runs.dedup();
        runs
    }

    fn count_after(&self, zone: Zone, due: DateTime<Utc>, end: DateTime<Utc>) -> u64 {
        // Count whole local days in constant time. Only the edges and days
        // near a clock change need individual runs.
        let start = due.date_naive().pred_opt().unwrap_or(NaiveDate::MIN);
        let last = end.date_naive().succ_opt().unwrap_or(NaiveDate::MAX);
        let mut count = 0;
        let mut previous = None;
        for day in std::iter::successors(Some(start), |d| d.succ_opt()).take_while(|d| *d <= last) {
            if !self.matches_date(day) {
                continue;
            }
            if let Some(offset) = steady_offset(zone, day) {
                let Some(first) = due.naive_utc().checked_add_offset(offset) else {
                    continue;
                };
                let Some(final_time) = end.naive_utc().checked_add_offset(offset) else {
                    continue;
                };
                if day < first.date() || day > final_time.date() {
                    continue;
                }
                if first.date() < day && day < final_time.date() {
                    count += self.hours.len() * self.minutes.len() * self.seconds.len();
                    continue;
                }
                let lower = if first.date() == day {
                    first.time().num_seconds_from_midnight() + 1
                } else {
                    0
                };
                let upper = if final_time.date() == day {
                    final_time.time().num_seconds_from_midnight()
                } else {
                    86_399
                };
                count += self
                    .seconds_of_day(lower / 3600..=upper / 3600)
                    .filter(|m| (lower..=upper).contains(m))
                    .count() as u64;
            } else {
                let mut runs = Vec::new();
                self.collect_runs(zone, day, &mut runs);
                runs.sort_unstable();
                runs.dedup();
                for t in runs {
                    if t > due && t <= end && previous != Some(t) {
                        count += 1;
                        previous = Some(t);
                    }
                }
            }
        }
        count
    }
}
