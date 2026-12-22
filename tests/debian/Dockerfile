FROM debian:bookworm-slim
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends cron gcc libc6-dev tzdata && rm -rf /var/lib/apt/lists/*
ENV TZ=America/New_York
RUN ln -sf /usr/share/zoneinfo/America/New_York /etc/localtime && echo America/New_York >/etc/timezone
