#!/bin/sh
set -eu
cd "$(dirname "$0")"
COPYFILE_DISABLE=1 tar --format=ustar -cf - clock.c run.sh | docker run --network none --rm -i cron-due-daemon-test sh -c 'cd /tmp && tar xf - && timeout 30 sh run.sh'
