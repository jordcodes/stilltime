# StillTime development

Keep the clock, schedule resolution, providers and storage independent of GPUI. Use injected Instants in tests. Avoid polling, network access and automatic updates. Test missing monitors and never substitute an arbitrary fullscreen target. Keep user edits separate from source snapshots.

Run cargo fmt --check, cargo clippy --all-targets -- -D warnings and cargo test. Verify native windows after any timing or rendering change. Update CHECKLIST.md and record hardware limitations honestly. Make focused commits. Do not push, tag or publish unless authorised.
