// Only cron loads this clock. Children record the minute at which cron
// forked them, so scheduling delays in the container cannot change the result.
#include <stdlib.h>
#include <stdio.h>
#include <time.h>
#include <unistd.h>

static time_t current, stop;
static pid_t daemon_pid;

__attribute__((constructor)) static void init(void) {
    current = atol(getenv("START"));
    stop = atol(getenv("END"));
    daemon_pid = getpid();
}

time_t time(time_t *out) {
    if (out) *out = current;
    return current;
}

unsigned int sleep(unsigned int seconds) {
    if (getpid() == daemon_pid) {
        usleep(20000);
        current += seconds;
        if (current > stop) {
            usleep(200000);
            exit(0);
        }
    }
    return 0;
}

pid_t fork(void) {
    extern pid_t __libc_fork(void);
    pid_t child = __libc_fork();
    if (child == 0) {
        char path[64];
        snprintf(path, sizeof(path), "/tmp/time-%d", getpid());
        FILE *fp = fopen(path, "w");
        if (fp) {
            fprintf(fp, "%ld\n", current / 60 * 60);
            fclose(fp);
        }
    }
    return child;
}
