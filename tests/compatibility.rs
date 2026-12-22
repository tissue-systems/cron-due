use chrono::{DateTime, Duration, Utc};

type Instant = DateTime<Utc>;

fn at(s: &str) -> Instant {
    s.parse().unwrap()
}

trait Calendar: Sized {
    fn latest(&self, t: Instant) -> Option<Instant>;
    fn next(&self, t: Instant) -> Option<Instant>;
}

#[cfg(feature = "named-zones")]
mod croner_comparison {
    use super::*;

    use croner::parser::{CronParser, FixedTimeRule, Seconds, Year};

    struct Croner(croner::Cron, chrono_tz::Tz);

    impl Calendar for Croner {
        fn latest(&self, t: Instant) -> Option<Instant> {
            self.0
                .find_previous_occurrence(&t.with_timezone(&self.1), true)
                .ok()
                .map(|d| d.to_utc())
        }

        fn next(&self, t: Instant) -> Option<Instant> {
            self.0
                .find_next_occurrence(&t.with_timezone(&self.1), false)
                .ok()
                .map(|d| d.to_utc())
        }
    }

    #[test]
    #[ignore = "diagnostic comparison"]
    fn croner_report() {
        let defaults = CronParser::builder();
        let fixed = defaults.fixed_time_rule(FixedTimeRule::NoWildcard);
        let five = fixed.seconds(Seconds::Disallowed).year(Year::Disallowed);

        for (name, builder, leading_star) in [
            ("Croner (defaults)", defaults, false),
            ("Croner (NoWildcard)", fixed, false),
            ("Croner (NoWildcard, five fields)", five, false),
            (
                "Croner (NoWildcard, five fields, sloppy ranges)",
                five.sloppy_ranges(true),
                false,
            ),
            (
                "Croner (NoWildcard, five fields, leading-star adapter)",
                five,
                true,
            ),
        ] {
            compare(name, |expr, tz| {
                let parser = if leading_star {
                    let fields: Vec<_> = expr.split_whitespace().collect();
                    let both = matches!(fields.as_slice(), [_, _, day, _, weekday]
                        if day.starts_with('*') || weekday.starts_with('*'));
                    builder.dom_and_dow(both)
                } else {
                    builder
                };
                let job = parser.build().parse(expr).ok()?;
                let zone = if tz.is_empty() {
                    chrono_tz::UTC
                } else {
                    tz.parse().unwrap()
                };
                Some(Croner(job, zone))
            });
        }
    }
}

fn out_of_scope(expr: &str) -> Option<&'static str> {
    let fields: Vec<&str> = expr.split_whitespace().collect();
    if fields.len() == 6 {
        return Some("seconds field");
    }
    if fields.len() != 5 {
        return None;
    }
    if fields[2].to_ascii_uppercase().contains('L') {
        return Some("last day of month");
    }
    if fields[4].to_ascii_uppercase().ends_with('L') {
        return Some("last weekday of month");
    }
    if fields[4].contains('#') {
        return Some("nth weekday of month");
    }
    let maxima = [59u32, 23, 31, 12, 7];
    for (field, max) in fields.iter().zip(maxima) {
        for part in field.split(',') {
            if let Some((_, step)) = part.split_once('/') {
                if step.parse::<u32>().map(|n| n > max).unwrap_or(false) {
                    return Some("step longer than the field");
                }
            }
        }
    }
    None
}

// cronsim's reverse iterator excludes its starting time. Our backward
// search includes it, so start one second before each recorded run.
fn compare<C: Calendar>(name: &str, parse: impl Fn(&str, &str) -> Option<C>) -> usize {
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("cronsim/vectors.json")).unwrap();
    let fmt = |d: Option<DateTime<Utc>>| {
        d.map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
            .unwrap_or_else(|| "none".into())
    };
    let second = Duration::seconds(1);
    let mut skipped: std::collections::BTreeMap<&str, usize> = Default::default();
    let mut failures = Vec::new();
    let mut checked = 0;

    let full = name == "cron-due";
    for expr in vectors["rejects"].as_array().unwrap() {
        let expr = expr.as_str().unwrap();
        if let Some(class) = out_of_scope(expr).filter(|_| !full) {
            *skipped.entry(class).or_default() += 1;
            continue;
        }
        checked += 1;
        if parse(expr, "").is_some() {
            failures.push(format!("accepted {expr:?}, which cronsim rejects"));
        }
    }

    for seq in vectors["sequences"].as_array().unwrap() {
        let expr = seq["expr"].as_str().unwrap();
        if let Some(class) = out_of_scope(expr).filter(|_| !full) {
            *skipped.entry(class).or_default() += 1;
            continue;
        }
        let tz = seq["tz"].as_str().unwrap();
        if !tz.is_empty() && !cfg!(feature = "named-zones") {
            *skipped.entry("named zone without named-zones").or_default() += 1;
            continue;
        }
        checked += 1;
        let Some(calendar) = parse(expr, tz) else {
            failures.push(format!("rejected {expr:?}, which cronsim accepts"));
            continue;
        };
        let tz = if tz.is_empty() { "UTC" } else { tz };
        let start = at(seq["start"].as_str().unwrap());
        let fires: Vec<DateTime<Utc>> = seq["fires"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| at(f.as_str().unwrap()))
            .collect();
        let mut check = |what: &str, from: DateTime<Utc>, got, want: DateTime<Utc>| {
            if got != Some(want) {
                failures.push(format!(
                    "{expr:?} in {tz:?}: {what}({}) = {}, cronsim returned {}",
                    fmt(Some(from)),
                    fmt(got),
                    fmt(Some(want))
                ));
            }
        };
        if seq["reverse"].as_bool().unwrap() {
            let mut from = start;
            for &want in &fires {
                check(
                    "last_due",
                    from - second,
                    calendar.latest(from - second),
                    want,
                );
                from = want;
            }
        } else {
            let mut from = start;
            for &want in &fires {
                check("next_due", from, calendar.next(from), want);
                check("last_due", want, calendar.latest(want), want);
                from = want;
            }
            for pair in fires.windows(2) {
                let just_before = pair[1] - second;
                check(
                    "last_due",
                    just_before,
                    calendar.latest(just_before),
                    pair[0],
                );
            }
        }
    }

    println!(
        "{}: {checked} cases, exclusions {skipped:?}, {} disagreements",
        name,
        failures.len()
    );
    for failure in &failures {
        println!("{failure}");
    }

    if full {
        assert_eq!(
            checked,
            if cfg!(feature = "named-zones") {
                599
            } else {
                431
            }
        );
        return failures.len();
    }
    for class in [
        "seconds field",
        "last day of month",
        "last weekday of month",
        "nth weekday of month",
        "step longer than the field",
    ] {
        assert!(
            skipped.get(class).copied().unwrap_or(0) > 0,
            "no vector skipped as {class}"
        );
    }
    assert_eq!(
        checked,
        if cfg!(feature = "named-zones") {
            391
        } else {
            282
        }
    );
    failures.len()
}

struct Deadline(cron_due::Schedule, cron_due::Zone);

impl Calendar for Deadline {
    fn latest(&self, t: Instant) -> Option<Instant> {
        self.0.last_due(self.1, t)
    }

    fn next(&self, t: Instant) -> Option<Instant> {
        self.0.next_due(self.1, t)
    }
}

#[test]
fn cronsim_vectors_agree() {
    let differences = compare("cron-due", |expr, tz| {
        Some(Deadline(expr.parse().ok()?, tz.parse().unwrap()))
    });
    assert_eq!(differences, 0);
}
