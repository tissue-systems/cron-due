# Changelog

## 0.1.0 (unreleased)

* Parse five-field cron schedules with Debian's day matching rules.
* Find the last run at or before a UTC instant and the first run strictly after it.
* Support fixed offsets and optional IANA time zones, including clock changes
  that move the local date back across midnight.
* Check for overdue jobs, iterate over missed runs and accept calendar aliases such as `@daily`.
* Accept optional seconds, month-end rules, nth weekdays and large steps.
* Warn about unexpected dates, uneven intervals and clock changes.
* Add optional Serde and Jiff support.
* Test against all 599 cronsim cases and add an opt-in Debian daemon test.
