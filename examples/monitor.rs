use chrono::{DateTime, Utc};
use cron_due::{Schedule, Status, Zone};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ny = chrono_tz::America::New_York;
    let zone: Zone = "America/New_York".parse()?;
    println!("Next scheduled run in New York (2026)");
    for (label, expr, from, expected) in [
        (
            "Spring fixed",
            "30 2 * * *",
            "2026-03-08T06:30:00Z",
            "2026-03-08T07:00:00Z",
        ),
        (
            "Spring hourly",
            "30 * * * *",
            "2026-03-08T06:30:00Z",
            "2026-03-08T07:30:00Z",
        ),
        (
            "Fall fixed",
            "30 1 * * *",
            "2026-11-01T05:30:00Z",
            "2026-11-02T06:30:00Z",
        ),
        (
            "Fall hourly",
            "30 * * * *",
            "2026-11-01T05:30:00Z",
            "2026-11-01T06:30:00Z",
        ),
    ] {
        let job: Schedule = expr.parse()?;
        let start: DateTime<Utc> = from.parse()?;
        let next = job.next_due(zone, start).ok_or("no run in search window")?;
        assert_eq!(next, expected.parse::<DateTime<Utc>>()?);
        let local = |t: DateTime<Utc>| t.with_timezone(&ny).format("%b %d %H:%M %Z").to_string();
        println!("{label:14} {expr:12} {} -> {}", local(start), local(next));
    }

    let backup: Schedule = "0 4 * * sun".parse()?;
    let utc: Zone = "UTC".parse()?;
    let success = "2026-03-08T04:27:00Z".parse()?;
    let checked_at = "2026-03-30T12:00:00Z".parse()?;
    let Some(Status::Overdue {
        first_missed,
        missed,
    }) = backup.check(utc, success, checked_at, chrono::Duration::minutes(30))
    else {
        return Err("expected an overdue backup".into());
    };
    assert_eq!(missed, 3);
    assert_eq!(backup.runs_between(utc, success, checked_at).count(), 3);
    let latest = backup
        .last_due(utc, checked_at)
        .ok_or("no previous backup")?;
    assert_eq!(
        first_missed,
        "2026-03-15T04:00:00Z".parse::<DateTime<Utc>>()?
    );
    assert_eq!(latest, "2026-03-29T04:00:00Z".parse::<DateTime<Utc>>()?);
    println!("\nSunday backup at 04:00 UTC");
    println!("Checked at     {checked_at}");
    println!("Last success   {success}");
    println!("First missed   {first_missed} ({missed} missed)");
    println!("Latest due     {latest}");
    Ok(())
}
