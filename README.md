# cron-due

`cron-due` checks whether a cron job is overdue. Given the last successful
check-in, it tells you when the first missed run was due and how many runs
you missed.

A job runs every five minutes with ten minutes of grace. If it last checked
in at noon, the 12:05 run is overdue at 12:16. The 12:10 and 12:15 runs
don't restart the grace period.

```rust
use chrono::Duration;
use cron_due::{Schedule, Status, Zone};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let job: Schedule = "*/5 * * * *".parse()?;
    let last_success = "2026-03-08T12:00:00Z".parse()?;
    let now = "2026-03-08T12:16:00Z".parse()?;
    let grace = Duration::minutes(10);

    assert_eq!(
        job.check(Zone::utc(), last_success, now, grace),
        Some(Status::Overdue {
            first_missed: "2026-03-08T12:05:00Z".parse()?,
            missed: 3,
        })
    );
    Ok(())
}
```

Until the first check-in, pass the job's creation time. `check` returns
`OnTime` through the due instant, `Late` during the grace period and
`Overdue` once the grace period has elapsed.

## Usage

Requires Rust 1.85 or later. For a local checkout, add these dependencies
to `Cargo.toml`.

```toml
[dependencies]
cron-due = { path = "../cron-due" }
chrono = "0.4"
```

Once 0.1.0 is on crates.io, use `cargo add cron-due@0.1 chrono@0.4`.

## Schedules

`Schedule` accepts five cron fields, an optional leading seconds field
and aliases such as `@daily`. Times are UTC instants. The zone sets the
local clock for the schedule.

* `last_due(zone, at)` includes a run exactly at `at`.
* `next_due(zone, at)` returns the first run strictly after `at`.
* `runs_between(zone, from, to)` excludes `from` and includes `to`.
  Use `.rev()` for newest first.
* `warnings(zone)` flags surprises such as the short gap between 12:56
  and 13:00 in `*/7 * * * *`.

`last_due`, `next_due` and `check` return `None` if they find no run within
3,000 local dates or reach the limits of Chrono's date range.

## Compatibility

Five-field schedules follow Debian cron's day and clock-change rules.
For example, `1 1 1-7 * */7` runs at 01:01 on the first Sunday of each
month. The leading `*` in `*/7` means both day fields must match.

| | cron-due | [Croner 5.1.0](https://crates.io/crates/croner) |
|---|---|---|
| Missed runs and grace periods | `Schedule::check` | Calculate from occurrences |
| First Sunday as `1-7 * */7` | Default | Set `dom_and_dow` per expression |
| Clock changes in the test suite | Default | `FixedTimeRule::NoWildcard` |
| Seconds, `L` and `#` | Yes | Yes |
| Schedule descriptions | No | Yes |

`cron-due` passes all 599 cases from [cronsim](https://github.com/cuu508/cronsim),
the Python library used by Healthchecks. See [compatibility](COMPATIBILITY.md)
for the supported syntax and the comparison with Croner.

## Cargo features

* `named-zones` (default) enables IANA names such as `America/New_York`.
  UTC and fixed offsets are always available.
* `serde` serializes schedules and zones as strings.
* `jiff` adds `last_due_jiff` and `next_due_jiff` for Jiff timestamps.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE)
at your option. See [third-party notices](NOTICE.md) for cron and cronsim.
