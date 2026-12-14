# Performance and comparison protocol

Initial targets are near-zero idle CPU, under 1% active CPU, under 30 MB idle and 50 MB active memory where possible, startup under one second, one process, zero background services or requests, and on-demand rendering.

## Short local sample

Apple M4 Max, macOS 26.6.2, built-in Retina panel, 1512 × 982 logical pixels. Release profile with the smoke feature, two windowed surfaces, no physical external display. The sample used one process. CPU is cumulative process CPU time divided by wall time with one full core equal to 100%. RSS includes shared mappings and is not private memory.

| Observation | Result |
| --- | --- |
| Idle, seconds 2–11 | 0.00 s CPU delta at 0.01 s resolution, 98.2–98.3 MiB RSS |
| Countdown and overtime, seconds 14–31 | 0.10 s CPU in 17 s, about 0.59% of one core, 98.4–101.7 MiB RSS |
| Packaged arm64 executable | 21,477,872 bytes |
| Packaged x64 executable | 22,297,280 bytes |
| App process to first visible window, arm64 | 307, 154, 151, 155, 150 ms, median 154 ms |
| First observed x64 launch under Rosetta | 4.16 s, translation overhead possible |

Memory exceeded both targets. An earlier build sampled around 74–78 MiB. Profile native graphics allocations, fonts, accessibility and the component library before considering a different renderer. The idle CPU result is below sample precision. These are short development observations. The launch probe measures WindowServer visibility, not first usable input or a cold boot. GPU, idle network tracing, cold startup, Intel hardware, Windows and physical external reliability are unmeasured. No OnlyT result is implied.

## Reproduce

Run `./scripts/rehearse.sh` on macOS with the display awake. It builds the smoke feature with temporary data, waits 12 seconds, counts from 15 through overtime, hides and reopens preview, then quits. Inspect target/rehearsal.log and target/rehearsal.samples for paired values and epoch time, CPU time, RSS in KiB and PID. The test checks key readings, so a heavily delayed frame can fail it. Rebuild without smoke for real use.

Run `swiftc scripts/startup.swift -o target/startup` and `target/startup "$PWD/dist/arm64/StillTime.app/Contents/MacOS/StillTime"`. This launches a test process with temporary HOME, polls WindowServer at roughly five-millisecond intervals and terminates that process. Use a separate account for cold tests.

For a fair comparison use identical physical hardware, OS, power mode, display layout, timer length, bell and network settings. Record five first launches after separate reboots, timing from launch to visible digits and successful input with an external camera. Report median and worst separately from warm launches. Record executable and extracted package bytes. Let each app settle for a minute. Sample five minutes idle and ten active at one-second intervals, first alone and then with identical Zoom and media workloads. Repeat three times alternating application order. Include the baseline media workload with no timer.

On Windows collect process CPU time, working set, private bytes, process count and GPU Engine utilization by PID in Performance Monitor. Inspect TCP connections and disk activity in Resource Monitor. On Mac use scripts/sample-mac.sh PID 600, Activity Monitor and Instruments Metal System Trace. Inspect network traffic and child processes. Record mean CPU, median and peak memory, graphics utilization, input lag, dropped frames, stopwatch error and correct placements per ten reconnects. Keep measurement tools consistent. Follow [the physical checklist](testing.md).
