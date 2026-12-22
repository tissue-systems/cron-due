use chrono::{DateTime, Utc};
use jiff::Timestamp;

use crate::{Schedule, Zone};

fn utc(at: Timestamp) -> Option<DateTime<Utc>> {
    let nanos = at.as_nanosecond();
    DateTime::from_timestamp(
        nanos.div_euclid(1_000_000_000) as i64,
        nanos.rem_euclid(1_000_000_000) as u32,
    )
}

impl Schedule {
    /// Like [`Self::last_due`], with Jiff timestamps. Returns `None` outside Jiff's range.
    #[must_use]
    pub fn last_due_jiff(&self, zone: Zone, at: Timestamp) -> Option<Timestamp> {
        let run = self.last_due(zone, utc(at)?)?;
        Timestamp::new(run.timestamp(), 0).ok()
    }

    /// Like [`Self::next_due`], with Jiff timestamps. Returns `None` outside Jiff's range.
    #[must_use]
    pub fn next_due_jiff(&self, zone: Zone, at: Timestamp) -> Option<Timestamp> {
        let run = self.next_due(zone, utc(at)?)?;
        Timestamp::new(run.timestamp(), 0).ok()
    }
}

#[test]
fn before_epoch() {
    let job: Schedule = "* * * * * *".parse().unwrap();
    let at = Timestamp::from_nanosecond(-1).unwrap();
    assert_eq!(job.last_due_jiff(Zone::utc(), at).unwrap().as_second(), -1);
    assert_eq!(job.next_due_jiff(Zone::utc(), at).unwrap().as_second(), 0);
}
