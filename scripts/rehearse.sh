#!/bin/bash
set -euo pipefail
cargo build --locked --release --features smoke
target/release/stilltime >target/rehearsal.log 2>&1 &
pid=$!
./scripts/sample-mac.sh "$pid" 31 >target/rehearsal.samples &
sampler=$!
wait "$pid"
wait "$sampler"
for view in speaker operator; do
  for value in 05:00 00:15 00:10 00:01 00:00 +00:01; do
    grep -Fx "$view $value" target/rehearsal.log
  done
done
grep -Fx reopened target/rehearsal.log
