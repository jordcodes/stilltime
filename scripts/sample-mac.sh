#!/bin/bash
# CPU time from ps is in minutes:seconds.hundredths. RSS is KiB.
set -eu
pid=${1:?pass StillTime pid}
for ((i=0;i<=${2:-60};i++)); do
  printf '%s ' "$(date +%s)"
  ps -p "$pid" -o time=,rss=,pid=
  sleep 1
done
