# Which cron expressions work?

Use five fields in this order. You can add seconds (0 to 59) at the front.
Six-field expressions follow the local clock through gaps and repetitions,
even for fixed times. Debian cron itself uses five fields.

In the day of month field, `L` selects the last day and `LW` the last Monday
through Friday date. In the weekday field, `5L` selects the last Friday and
`1#2` the second Monday. A step longer than the field selects only its start.

| Field | Values |
|---|---|
| Minute | 0 to 59 |
| Hour | 0 to 23 |
| Day of month | 1 to 31 |
| Month | 1 to 12 or an English month name |
| Day of week | 0 to 7 or an English weekday name. Sunday is 0 or 7. |

You can mix lists, ascending ranges and steps. For instance, `5/15` in the minute
field means `5,20,35,50`. Use two numbers or two names in a range. A step on a
name needs a range, as in `mon-fri/2`.

Names are case insensitive. Full names and three-letter abbreviations work, as
do `tues` and `thurs`. The parser accepts up to 128 bytes per expression and 64
per field. It rejects year fields, ranges that wrap around and steps of zero.

You can also use `@hourly`, `@daily` (`@midnight`), `@weekly`, `@monthly` or
`@yearly` (`@annually`). A restart has no calendar time, so `@reboot` is an error.

## When do the two day fields match?

`0 9 1 * mon` runs at 09:00 on the first of each month and every Monday.
Both day fields are restricted, so either can match.

If either day field starts with `*`, both must match. That makes
`0 9 1-7 * */7` a way to schedule the first Sunday of each month. The bare
`?` wildcard also works in either day field.

## What happens when the clocks change?

Debian cron distinguishes fixed times from schedules that use a wildcard in
the minute or hour field. The distinction depends on how you write the schedule.

* With `30 1 * * *`, neither field starts with `*`. If the clock skips 01:30,
  the job runs at the first valid minute after the gap. If 01:30 occurs twice,
  the job runs at the first occurrence.
* With `30 * * * *`, the hour starts with `*`. The job runs every time the
  clock reads 30 minutes past the hour, including both copies of a repeated hour.

If several scheduled times move to the same instant, the library returns that
instant once. These rules cover ordinary daylight saving changes. The tests
don't cover manual clock resets, skipped dates or leap seconds. The library
doesn't simulate a daemon restarting after downtime.

## How we tested it

The [comparison test](tests/compatibility.rs) uses the test suite from
[cronsim 2.7](https://github.com/cuu508/cronsim/tree/fd2e617787e94b15beee27fee6ebe6cbe79a72a2).
It checks invalid expressions and walks the recorded runs in both directions.
For forward sequences it also checks the deadline itself and one second before
each subsequent deadline.

```sh
cargo test --locked --test compatibility -- --include-ignored --nocapture
```

The current parser runs all 599 cases, or 431 without named zones.
The Croner comparison uses a subset of 391 five-field cases.
The table groups the other 208 by the first exclusion from that comparison.

| Excluded syntax | Cases |
|---|---:|
| Sixth field for seconds | 106 |
| Last day or last weekday of a month (`L`, `LW`) | 34 |
| Last occurrence of a specific weekday (`5L`) | 34 |
| Nth weekday (`1#2`) | 24 |
| Step greater than the field maximum | 10 |

### Testing the Debian daemon

The opt-in test runs Debian cron in a container. A clock shim advances the
daemon through the two New York clock changes in 2026. It records six job
starts and compares them with `runs_between`. The host clock stays unchanged.

```sh
docker build -t cron-due-daemon-test tests/debian
cargo test --test debian -- --ignored --nocapture
docker image rm cron-due-daemon-test
```

### Comparison with Croner

For these 391 cases, the comparison searches backward
inclusively and forward exclusively. A single sequence can produce multiple
differences.

| Configuration | Differences |
|---|---:|
| cron-due 0.1.0 | 0 |
| Croner 5.1.0 with NoWildcard, five fields and the day adapter below | 3 |
| NoWildcard and five fields | 77 |
| NoWildcard alone | 78 |
| NoWildcard, five fields and sloppy ranges | 82 |
| Croner defaults | 117 |

`NoWildcard` resolves all 39 differences around clock changes in these fixtures.
Disabling seconds and years also rejects a seven-field expression that the
default parser accepts.

Of the remaining 77 differences, 74 come from `1 1 1-7 * */7`. If you control
the input, you can write `1 1 1-7 * +SUN` in Croner. To read five-field crontabs
without rewriting them, the comparison also tries an adapter. It calls
`dom_and_dow(true)` when either day field starts with `*`, and
`dom_and_dow(false)` otherwise. This is a choice made by the caller for each
expression.

That leaves three parsing differences. Croner accepts `* * 30 2 *` and
`* * 31 4 *`, and rejects `5/15 * * * *`. Enabling `sloppy_ranges` accepts that step but also accepts six invalid inputs. The results apply to the recorded
cases. For example, the two libraries can still classify a stepped hour range
without a leading star differently.

The comparison prints each difference. Only disagreements between cron-due
and cronsim fail the test.

To rebuild the fixtures, run `python3 -B gen_vectors.py > vectors.json` in
[tests/cronsim](tests/cronsim/) with Python 3.10 or later and the IANA time zone
database installed. Review the diff before committing it.
