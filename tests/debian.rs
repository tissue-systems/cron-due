#![cfg(feature = "named-zones")]
use cron_due::{Schedule, Zone};
use std::process::Command;

#[test]
#[ignore = "build the Debian test image first"]
fn new_york_clock_changes() {
    let output = Command::new("sh")
        .arg("tests/debian/run-container.sh")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let zone: Zone = "America/New_York".parse().unwrap();
    let mut expected = Vec::new();
    for (fixed, start, end) in [
        ("30 2 * * *", "2026-03-08T06:25:00Z", "2026-03-08T07:35:00Z"),
        ("30 1 * * *", "2026-11-01T05:25:00Z", "2026-11-01T06:35:00Z"),
    ] {
        for (name, expr) in [("fixed", fixed), ("hourly", "30 * * * *")] {
            let job: Schedule = expr.parse().unwrap();
            for run in job.runs_between(zone, start.parse().unwrap(), end.parse().unwrap()) {
                expected.push(format!("{name} {}", run.timestamp()));
            }
        }
    }
    expected.sort();
    assert_eq!(expected.len(), 6);
    let actual = String::from_utf8(output.stdout).unwrap();
    println!("{actual}");
    assert_eq!(actual.lines().collect::<Vec<_>>(), expected);
}
