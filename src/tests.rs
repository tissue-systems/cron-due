use super::*;

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn due(expr: &str, zone: &str, reference: &str) -> String {
    let schedule: Schedule = expr.parse().unwrap();
    schedule
        .last_due(zone.parse().unwrap(), at(reference))
        .unwrap()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn next(expr: &str, zone: &str, reference: &str) -> String {
    let schedule: Schedule = expr.parse().unwrap();
    schedule
        .next_due(zone.parse().unwrap(), at(reference))
        .unwrap()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[test]
fn weekdays_mean_monday_to_friday() {
    assert_eq!(
        due("0 9 * * 1-5", "", "2026-09-18T12:00:00Z"),
        "2026-09-18T09:00:00Z"
    );
    assert_eq!(
        due("0 9 * * 1-5", "", "2026-09-20T12:00:00Z"),
        "2026-09-18T09:00:00Z"
    );
    assert_eq!(
        due("0 9 * * mon-fri", "", "2026-09-20T12:00:00Z"),
        "2026-09-18T09:00:00Z"
    );
}

#[test]
fn sunday_is_zero_and_seven() {
    assert_eq!(
        due("0 9 * * 0", "", "2026-09-21T12:00:00Z"),
        "2026-09-20T09:00:00Z"
    );
    assert_eq!(
        due("0 9 * * 7", "", "2026-09-21T12:00:00Z"),
        "2026-09-20T09:00:00Z"
    );
    assert_eq!(
        due("0 9 * * sun", "", "2026-09-21T12:00:00Z"),
        "2026-09-20T09:00:00Z"
    );
}

#[test]
fn latest_includes_the_exact_deadline() {
    assert_eq!(
        due("15 2 * * *", "", "2026-09-18T01:00:00Z"),
        "2026-09-17T02:15:00Z"
    );
    assert_eq!(
        due("15 2 * * *", "", "2026-09-18T02:15:00Z"),
        "2026-09-18T02:15:00Z"
    );
    assert_eq!(
        due("15 2 * * *", "", "2026-09-18T02:14:59Z"),
        "2026-09-17T02:15:00Z"
    );
    assert_eq!(
        due("15 2 * * *", "", "2026-09-18T03:15:00Z"),
        "2026-09-18T02:15:00Z"
    );
}

#[test]
fn tuesday_still_points_to_mondays_run() {
    assert_eq!(
        due("0 6 * * 1", "", "2026-09-15T18:00:00Z"),
        "2026-09-14T06:00:00Z"
    );
}

#[test]
fn fixed_offsets_can_cross_midnight() {
    assert_eq!(
        due("15 2 * * *", "+0530", "2026-09-18T12:00:00Z"),
        "2026-09-17T20:45:00Z"
    );
    assert_eq!(
        due("15 2 * * *", "-0800", "2026-09-18T12:00:00Z"),
        "2026-09-18T10:15:00Z"
    );
}

#[cfg(feature = "named-zones")]
#[test]
fn named_zones_follow_daylight_saving() {
    assert_eq!(
        due("15 2 * * *", "America/Los_Angeles", "2026-09-18T12:00:00Z"),
        "2026-09-18T09:15:00Z"
    );
    assert_eq!(
        due("15 2 * * *", "America/Los_Angeles", "2026-12-18T12:00:00Z"),
        "2026-12-18T10:15:00Z"
    );
}

#[test]
fn either_restricted_day_field_can_match() {
    assert_eq!(
        due("0 0 1 * 1", "", "2026-09-14T12:00:00Z"),
        "2026-09-14T00:00:00Z"
    );
    assert_eq!(
        due("0 0 1 * *", "", "2026-09-14T12:00:00Z"),
        "2026-09-01T00:00:00Z"
    );
}

#[test]
fn numeric_and_named_months_agree() {
    assert_eq!(
        due("0 0 1 1 *", "", "2026-09-14T12:00:00Z"),
        "2026-01-01T00:00:00Z"
    );
    assert_eq!(
        due("0 0 1 jan *", "", "2026-09-14T12:00:00Z"),
        "2026-01-01T00:00:00Z"
    );
}

#[test]
fn finds_the_last_leap_day() {
    assert_eq!(
        due("0 3 29 2 *", "", "2026-09-14T12:00:00Z"),
        "2024-02-29T03:00:00Z"
    );
}

#[test]
fn latest_with_lists_and_steps() {
    assert_eq!(
        due("0 */6 * * *", "", "2026-09-18T13:30:00Z"),
        "2026-09-18T12:00:00Z"
    );
    assert_eq!(
        due("0,30 * * * *", "", "2026-09-18T13:29:00Z"),
        "2026-09-18T13:00:00Z"
    );
    assert_eq!(
        due("0,30 * * * *", "", "2026-09-18T13:31:00Z"),
        "2026-09-18T13:30:00Z"
    );
}

#[test]
fn rejects_empty_expressions_unknown_macros_and_missing_fields() {
    for expr in ["", "@invalid", "0 0 * *"] {
        assert!(expr.parse::<Schedule>().is_err(), "{expr:?}");
    }
}

#[test]
fn validation_names_the_field_and_the_dialect() {
    assert!("15 2 * * *".parse::<Schedule>().is_ok());
    assert!("15 2 * * mon-fri".parse::<Schedule>().is_ok());
    let err = "15 2 * * 8".parse::<Schedule>().unwrap_err().to_string();
    assert!(err.contains("day-of-week"), "{err}");
    assert!(err.contains("outside 0-7"), "{err}");
    assert!(err.contains("Sunday is 0 or 7"), "{err}");
    let err = "60 2 * * *".parse::<Schedule>().unwrap_err().to_string();
    assert!(err.contains("minute"), "{err}");
    let err = "0 0 30 2 *".parse::<Schedule>().unwrap_err().to_string();
    assert!(err.contains("never fire"), "{err}");
    assert!("0 0 29 2 *".parse::<Schedule>().is_ok());
}

#[test]
fn parses_utc_and_signed_offsets() {
    assert!("".parse::<Zone>().is_ok());
    assert!("UTC".parse::<Zone>().is_ok());
    assert!("+0530".parse::<Zone>().is_ok());
    assert!("-08:00".parse::<Zone>().is_ok());
    assert!("+53".parse::<Zone>().is_err());
    assert!("Europe/Berlin!".parse::<Zone>().is_err());
    assert!("+2500".parse::<Zone>().is_err());
    assert!("-1500".parse::<Zone>().is_err());
    assert!("+0999".parse::<Zone>().is_err());
    assert!("+1400".parse::<Zone>().is_ok());
    assert!("+".parse::<Zone>().is_err());
    assert!("-5".parse::<Zone>().is_err());
}

#[cfg(feature = "named-zones")]
#[test]
fn rejects_unknown_iana_names() {
    assert!("Europe/Berlin".parse::<Zone>().is_ok());
    assert!("Middle/Earth".parse::<Zone>().is_err());
}

#[test]
fn next_due_excludes_the_starting_instant() {
    assert_eq!(
        next("*/5 * * * *", "", "2026-03-05T04:17:31Z"),
        "2026-03-05T04:20:00Z"
    );
    assert_eq!(
        next("*/5 * * * *", "", "2026-03-05T04:20:00Z"),
        "2026-03-05T04:25:00Z"
    );
    assert_eq!(
        next("15 2 * * *", "", "2026-03-05T12:00:00Z"),
        "2026-03-06T02:15:00Z"
    );
    assert_eq!(
        next("0 4 * * 0", "", "2026-03-08T04:00:12Z"),
        "2026-03-15T04:00:00Z"
    );
    assert_eq!(
        next("15 2 * * *", "+0530", "2026-03-05T12:00:00Z"),
        "2026-03-05T20:45:00Z"
    );
}

#[cfg(feature = "named-zones")]
#[test]
fn fixed_and_hourly_jobs_across_dst() {
    assert_eq!(
        due("30 2 * * *", "America/New_York", "2026-03-08T12:00:00Z"),
        "2026-03-08T07:00:00Z"
    );
    assert_eq!(
        next("30 2 * * *", "America/New_York", "2026-03-07T12:00:00Z"),
        "2026-03-08T07:00:00Z"
    );
    assert_eq!(
        due("30 1 * * *", "America/New_York", "2026-11-01T12:00:00Z"),
        "2026-11-01T05:30:00Z"
    );
    assert_eq!(
        next("30 1 * * *", "America/New_York", "2026-11-01T05:30:00Z"),
        "2026-11-02T06:30:00Z"
    );
    assert_eq!(
        next("30 * * * *", "America/New_York", "2026-03-08T06:30:00Z"),
        "2026-03-08T07:30:00Z"
    );
    assert_eq!(
        next("30 * * * *", "America/New_York", "2026-11-01T05:30:00Z"),
        "2026-11-01T06:30:00Z"
    );
}

#[test]
fn rejects_oversized_ranges_before_expansion() {
    let err = "0-1000000000 * * * *"
        .parse::<Schedule>()
        .unwrap_err()
        .to_string();
    assert!(err.contains("minute"), "{err}");
    assert!("* 0-4294967296 * * *".parse::<Schedule>().is_err());
    assert!("* * * * 0-99999999999999999999"
        .parse::<Schedule>()
        .is_err());
}

mod properties {
    use super::*;
    use quickcheck::{quickcheck, QuickCheck, TestResult};

    const ZONES: &[&str] = &[
        "",
        "UTC",
        "+0530",
        "-0800",
        "Europe/Riga",
        "America/New_York",
        "Australia/Lord_Howe",
    ];

    fn field(pick: u8, n: u8, lo: u32, span: u32) -> String {
        let a = lo + u32::from(n) % span;
        let b = lo + u32::from(n / 3) % span;
        match pick % 6 {
            0 => "*".into(),
            1 => a.to_string(),
            2 => format!("{}-{}", a.min(b), a.max(b)),
            3 => format!("*/{}", 1 + u32::from(n) % span),
            4 => format!("{a},{b}"),
            _ => format!("{}-{}/{}", a.min(b), a.max(b), 1 + u32::from(n) % 7),
        }
    }

    fn expr(picks: [u8; 5], ns: [u8; 5]) -> String {
        [(0, 60), (0, 24), (1, 31), (1, 12), (0, 8)]
            .iter()
            .enumerate()
            .map(|(i, (lo, span))| field(picks[i], ns[i], *lo, *span))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn instant(secs: u32) -> DateTime<Utc> {
        DateTime::from_timestamp(946_684_800 + i64::from(secs) % (100 * 365 * 86_400), 0).unwrap()
    }

    quickcheck! {
        fn walking_forward_then_backward_recovers_each_run(seed: u32, index: u8, pattern: u8) -> bool {
            let expressions = ["0 0 * * *", "*/15 * * * *", "30 1 * * *", "0 9 1-7 * */7", "@weekly"];
            let job: Schedule = expressions[pattern as usize % expressions.len()].parse().unwrap();
            let zone = ZONES[index as usize % ZONES.len()].parse().unwrap_or_else(|_| Zone::utc());
            let mut cursor = instant(seed);
            for _ in 0..4 {
                let due = job.next_due(zone, cursor).unwrap();
                let next = job.next_due(zone, due).unwrap();
                if job.last_due(zone, next - Duration::nanoseconds(1)) != Some(due) {
                    return false;
                }
                cursor = due;
            }
            true
        }

        fn parsers_never_panic(expr: String, tz: String) -> bool {
            let _ = expr.parse::<Schedule>();
            let _ = tz.parse::<Zone>();

            true
        }
    }

    #[test]
    fn runs_bracket_the_reference_time() {
        fn prop(
            picks: (u8, u8, u8, u8, u8),
            ns: (u8, u8, u8, u8, u8),
            zone: u8,
            t: u32,
        ) -> TestResult {
            let e = expr(
                [picks.0, picks.1, picks.2, picks.3, picks.4],
                [ns.0, ns.1, ns.2, ns.3, ns.4],
            );
            let tz = ZONES[usize::from(zone) % ZONES.len()];
            let (Ok(job), Ok(zone)) = (e.parse::<Schedule>(), tz.parse::<Zone>()) else {
                return TestResult::discard();
            };
            let t = instant(t);
            let before = job.last_due(zone, t);
            let after = job.next_due(zone, t);
            let ok = before.is_none_or(|b| b <= t)
                && after.is_none_or(|a| a > t && job.last_due(zone, a) == Some(a));
            if !ok {
                eprintln!("{e} in {tz:?} at {t}: {before:?} {after:?}");
            }
            TestResult::from_bool(ok)
        }
        QuickCheck::new().tests(500).quickcheck(
            prop as fn((u8, u8, u8, u8, u8), (u8, u8, u8, u8, u8), u8, u32) -> TestResult,
        );
    }
}

#[test]
fn leap_day_across_a_non_leap_century() {
    let job: Schedule = "0 0 29 feb *".parse().unwrap();
    let zone = "UTC".parse().unwrap();
    let first = at("2096-02-29T00:00:00Z");
    let second = at("2104-02-29T00:00:00Z");
    assert_eq!(job.next_due(zone, first), Some(second));
    assert_eq!(
        job.last_due(zone, second - Duration::seconds(1)),
        Some(first)
    );
}

#[test]
fn malformed_offsets_and_unavailable_names_are_errors() {
    for s in [
        "+14:01",
        "-14:59",
        "+0:530",
        "+05::30",
        "-01:60",
        "+１２３４",
    ] {
        assert_eq!(s.parse::<Zone>().unwrap_err(), ZoneError::InvalidOffset);
    }
    assert_eq!(
        "Middle/Earth".parse::<Zone>().unwrap_err(),
        if cfg!(feature = "named-zones") {
            ZoneError::UnknownName
        } else {
            ZoneError::DatabaseDisabled
        }
    );
}

#[test]
fn bounded_input_and_date_arithmetic() {
    assert!("*".repeat(129).parse::<Schedule>().is_err());
    assert!(format!("{} * * * *", "1".repeat(65))
        .parse::<Schedule>()
        .is_err());
    let job: Schedule = "* * * * *".parse().unwrap();
    let utc = "UTC".parse().unwrap();
    assert_eq!(job.next_due(utc, DateTime::<Utc>::MAX_UTC), None);
    assert_eq!(
        job.last_due(utc, DateTime::<Utc>::MIN_UTC),
        Some(DateTime::<Utc>::MIN_UTC)
    );
}

#[cfg(feature = "named-zones")]
#[test]
fn midnight_before_the_st_johns_rollback() {
    let zone = "America/St_Johns".parse().unwrap();
    let midnight: Schedule = "0 0 * * *".parse().unwrap();
    let first = at("2010-11-07T02:30:00Z");
    let rollback = at("2010-11-07T02:31:00Z");
    assert_eq!(midnight.last_due(zone, rollback), Some(first));
    assert_eq!(
        midnight.next_due(zone, first),
        Some(at("2010-11-08T03:30:00Z"))
    );
}

#[cfg(feature = "named-zones")]
#[test]
fn repeated_midnight_keeps_runs_in_utc_order() {
    let zone = "America/St_Johns".parse().unwrap();
    let minute: Schedule = "* * * * *".parse().unwrap();
    let saturday: Schedule = "* * * * sat".parse().unwrap();
    let sunday: Schedule = "* * * * sun".parse().unwrap();
    let midnight = at("2010-11-07T02:30:00Z");
    let rollback = midnight + Duration::minutes(1);
    let second_midnight = midnight + Duration::hours(1);

    // The local calendar reads Saturday, Sunday, Saturday, then Sunday again.
    assert_eq!(saturday.next_due(zone, midnight), Some(rollback));
    assert_eq!(sunday.last_due(zone, rollback), Some(midnight));
    assert_eq!(sunday.next_due(zone, midnight), Some(second_midnight));
    for t in [
        midnight,
        rollback,
        second_midnight - Duration::minutes(1),
        second_midnight,
    ] {
        assert_eq!(minute.last_due(zone, t), Some(t));
        assert_eq!(minute.next_due(zone, t), Some(t + Duration::minutes(1)));
    }
}

#[test]
fn display_preserves_the_lexical_rules() {
    let first_sunday: Schedule = "  1  1 1-7 * */7 ".parse().unwrap();
    assert_eq!(first_sunday.to_string(), "1 1 1-7 * */7");
    assert_eq!(
        first_sunday.to_string().parse::<Schedule>().unwrap(),
        first_sunday
    );
    assert_ne!(first_sunday, "1 1 1-7 * sun".parse().unwrap());
    assert_eq!(
        "0 0 * * 7".parse::<Schedule>().unwrap(),
        "0 0 * * SUN".parse().unwrap()
    );
    assert_ne!(
        "0 * * * *".parse::<Schedule>().unwrap(),
        "0 0-23 * * *".parse().unwrap()
    );
}

#[test]
fn leading_star_changes_the_first_sunday_rule() {
    let start = "2020-01-01T00:00:00Z";
    assert_eq!(next("1 1 1-7 * */7", "UTC", start), "2020-01-05T01:01:00Z");
    assert_eq!(next("1 1 1-7 * sun", "UTC", start), "2020-01-01T01:01:00Z");
}

#[cfg(feature = "named-zones")]
#[test]
fn hourly_runs_follow_both_sides_of_offset_changes() {
    use chrono::Offset;

    let job: Schedule = "0 * * * *".parse().unwrap();
    for name in [
        "America/St_Johns",
        "America/Goose_Bay",
        "America/Havana",
        "America/New_York",
        "America/Santiago",
        "Australia/Lord_Howe",
        "Europe/Riga",
        "Asia/Beirut",
        "Pacific/Auckland",
        "Antarctica/Casey",
    ] {
        let zone: Zone = name.parse().unwrap();
        let tz: chrono_tz::Tz = name.parse().unwrap();
        for year in [2010, 2026] {
            let start = at(&format!("{year}-01-01T00:00:00Z"));
            let offset = |t: DateTime<Utc>| t.with_timezone(&tz).offset().fix();
            for day in 0..365 {
                let begin = start + Duration::days(day);
                let end = begin + Duration::days(1);
                if offset(begin) == offset(end) {
                    continue;
                }
                // Walk UTC minutes independently of the evaluator's local-date search.
                let change = (1..=1440)
                    .map(|m| begin + Duration::minutes(m))
                    .find(|&t| offset(t) != offset(begin))
                    .unwrap();
                let runs: Vec<_> = (-240..=240)
                    .map(|m| change + Duration::minutes(m))
                    .filter(|t| t.with_timezone(&tz).minute() == 0)
                    .collect();
                for minute in [-1, 0, 1] {
                    let t = change + Duration::minutes(minute);
                    let latest = runs.iter().copied().rfind(|&r| r <= t);
                    let next = runs.iter().copied().find(|&r| r > t);
                    assert_eq!(job.last_due(zone, t), latest, "{name} at {t}");
                    assert_eq!(job.next_due(zone, t), next, "{name} at {t}");
                }
            }
        }
    }
}

#[test]
fn aliases_preserve_display_and_compare_by_schedule() {
    use std::collections::HashSet;
    for (name, expr) in [
        ("@hourly", "0 * * * *"),
        ("@daily", "0 0 * * *"),
        ("@midnight", "0 0 * * *"),
        ("@weekly", "0 0 * * sun"),
        ("@monthly", "0 0 1 * *"),
        ("@yearly", "0 0 1 jan *"),
        ("@annually", "0 0 1 jan *"),
    ] {
        let job = name.parse::<Schedule>().unwrap();
        assert_eq!(job.to_string(), name);
        let jobs = HashSet::from([job]);
        assert!(jobs.contains(&expr.parse::<Schedule>().unwrap()));
    }
    assert!("@reboot"
        .parse::<Schedule>()
        .unwrap_err()
        .to_string()
        .contains("restart"));
}

#[test]
fn the_first_missed_run_starts_the_grace_period() {
    let job: Schedule = "*/5 * * * *".parse().unwrap();
    let reference = at("2026-03-05T04:17:31Z");
    let due = at("2026-03-05T04:20:00Z");
    let grace = Duration::minutes(10);
    let check = |t| job.check(Zone::utc(), reference, t, grace).unwrap();
    assert_eq!(check(due), Status::OnTime { next_due: due });
    assert_eq!(check(due + grace), Status::Late { due });
    assert_eq!(
        check(due + grace + Duration::nanoseconds(1)),
        Status::Overdue {
            first_missed: due,
            missed: 3
        }
    );
    assert_eq!(
        check(due + Duration::weeks(1)),
        Status::Overdue {
            first_missed: due,
            missed: 2017
        }
    );
}

#[test]
fn mixed_iteration_excludes_the_start_and_includes_the_end() {
    let job: Schedule = "@weekly".parse().unwrap();
    let from = at("2026-03-08T00:00:00Z");
    let to = at("2026-03-29T00:00:00Z");
    let mut runs = job.runs_between(Zone::utc(), from, to);
    assert_eq!(runs.next_back(), Some(to));
    assert_eq!(runs.next(), Some(from + Duration::weeks(1)));
    assert_eq!(runs.next_back(), Some(from + Duration::weeks(2)));
    assert_eq!(runs.next(), None);
    assert_eq!(job.runs_between(Zone::utc(), to, from).next(), None);
    assert_eq!(job.runs_between(Zone::utc(), to, to).next_back(), None);
}

#[cfg(feature = "named-zones")]
#[test]
fn missed_counts_match_the_calendar_across_clock_changes() {
    for (tz, start) in [
        (chrono_tz::America::St_Johns, "2010-11-06T04:00:00Z"),
        (chrono_tz::America::New_York, "2026-03-07T17:00:00Z"),
        (chrono_tz::America::New_York, "2026-10-31T00:00:00Z"),
        (chrono_tz::Australia::Lord_Howe, "2026-10-03T03:00:00Z"),
    ] {
        let zone = Zone::from(tz);
        let from = at(start);
        let to = from + Duration::days(4);
        for expr in [
            "30 * * * *",
            "0 0 * * *",
            "30 1 * * *",
            "0,30 2 * * *",
            "*/15 * * * *",
        ] {
            let job: Schedule = expr.parse().unwrap();
            let runs: Vec<_> = job.runs_between(zone, from, to).collect();
            assert_eq!(
                job.runs_between(zone, from, to).rev().collect::<Vec<_>>(),
                runs.iter().copied().rev().collect::<Vec<_>>()
            );
            let mut cursor = from;
            for &due in &runs {
                assert_eq!(
                    job.next_due(zone, cursor),
                    Some(due),
                    "{tz} {expr} at {cursor}"
                );
                assert_eq!(job.last_due(zone, due), Some(due));
                cursor = due;
            }
            assert!(job.next_due(zone, cursor).unwrap() > to);
            assert_eq!(
                job.check(zone, from, to, Duration::zero()),
                Some(Status::Overdue {
                    first_missed: runs[0],
                    missed: runs.len() as u64
                })
            );
        }
    }
}

#[test]
fn second_precision_across_midnight() {
    let job: Schedule = "*/10 * * * * *".parse().unwrap();
    let from = at("2026-01-01T23:59:49.900Z");
    let to = at("2026-01-02T00:00:10Z");
    let zone = Zone::utc();
    let first_missed = at("2026-01-01T23:59:50Z");
    assert_eq!(job.next_due(zone, from), Some(first_missed));
    assert_eq!(job.last_due(zone, to), Some(to));
    assert_eq!(job.runs_between(zone, from, to).count(), 3);
    assert_eq!(
        job.check(zone, from, to, Duration::zero()),
        Some(Status::Overdue {
            first_missed,
            missed: 3
        })
    );
}
