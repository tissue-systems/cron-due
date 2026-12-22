# cron-due

Is a cron job overdue? Give cron-due the last successful check-in and a grace
period. It tells you when the first missing run was due and how many runs
you missed. It follows Debian cron's day and clock-change rules, with tests
from [cronsim](https://github.com/cuu508/cronsim), the Python library behind Healthchecks.

## Which crate fits your job?

| What you need | cron-due 0.1.0 | [Croner 5.1.0](https://crates.io/crates/croner) |
|---|---|---|
| First missed run, count and grace period | One call to `check` | Compute from occurrences |
| Previous and next runs in an IANA zone | Yes, with the default `named-zones` feature | Yes |
| Debian clock changes in our fixtures | Default | Set `FixedTimeRule::NoWildcard` |
| First Sunday written as `1-7 * */7` | Default | Set `dom_and_dow` per expression |
| Seconds, `L`, `#` and descriptions | No | Yes |

## Checking a weekly backup

A backup runs every Sunday at 04:00 UTC. It last checked in on March 8.
By March 30, three backups are missing. The outage started on March 15,
even though the most recent backup was due yesterday.

```rust
use chrono::Duration;
use cron_due::{Schedule, Status, Zone};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let backup: Schedule = "0 4 * * sun".parse()?;
    let zone: Zone = "UTC".parse()?;
    let success = "2026-03-08T04:27:00Z".parse()?;
    let now = "2026-03-30T12:00:00Z".parse()?;

    let status = backup.check(zone, success, now, Duration::minutes(30));
    assert_eq!(status, Some(Status::Overdue {
        first_missed: "2026-03-15T04:00:00Z".parse()?,
        missed: 3,
    }));
    Ok(())
}
```

For a new job, pass its creation time until it reports a success. The job
is on time through the due instant, late during the grace period, and overdue
once grace expires. A later run never resets the grace period.

## Installation

Until 0.1.0 is on crates.io, use a local checkout.

```sh
cargo add --path ../cron-due
cargo add chrono@0.4
```

After release, use `cargo add cron-due@0.1 chrono@0.4`. Rust 1.85 or newer
is required. Disable the default `named-zones` feature if you only need UTC
and fixed offsets.

## Looking up runs

* `last_due(zone, at)` includes a run exactly at `at`.
* `next_due(zone, at)` starts strictly after `at`.
* `runs_between(zone, from, to)` excludes `from` and includes `to`.
  Use `.rev()` for a history chart with the newest run first.

The lookups and `check` return `None` when the search reaches its limit
of 3,000 local dates or runs out of representable dates. Times are UTC
instants. The zone determines which local clock the job follows.

## When to use Croner

[Croner](https://crates.io/crates/croner) supports seconds, `L`, `#` and
schedule descriptions. Choose it when you need those features. Its
`FixedTimeRule::NoWildcard` matches the clock changes in our test cases.

Use cron-due to monitor existing five-field crontabs. For example,
`1 1 1-7 * */7` runs on the first Sunday of each month. The leading
star means both day fields have to match. Croner can express this with
`+SUN` or a per-expression parser setting. With that setting and its
five-field parser, Croner 5.1.0 differs from cronsim in three of the 391
cases we cover. It accepts February 30 and April 31 and rejects `5/15`
in the minute field. cron-due matches all 391.

See [compatibility](COMPATIBILITY.md) for aliases, clock changes, excluded
cases and the commands to reproduce the comparison. Run
`cargo run --example monitor` for a New York clock change and the backup check.

## License

Choose MIT or Apache-2.0 for the original code. See [third-party notices](NOTICE.md)
for the cron and cronsim licenses.
