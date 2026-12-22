#!/bin/sh
set -eu
gcc -O2 -Wall -shared -fPIC clock.c -o /tmp/clock.so
: >/etc/crontab
: >/tmp/runs
run() {
    printf '%s root echo fixed $(cat /tmp/time-$$) >> /tmp/runs\n' "$1" > /etc/cron.d/test
    echo '30 * * * * root echo hourly $(cat /tmp/time-$$) >> /tmp/runs' >> /etc/cron.d/test
    START=$(date -u -d "$2" +%s) END=$(date -u -d "$3" +%s) LD_PRELOAD=/tmp/clock.so /usr/sbin/cron -f
}
run '30 2 * * *' '2026-03-08 06:25' '2026-03-08 07:35'
run '30 1 * * *' '2026-11-01 05:25' '2026-11-01 06:35'
sort /tmp/runs
