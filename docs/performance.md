# Performance and comparison protocol

Initial targets are near-zero idle CPU, under 1% active CPU, under 30 MB idle and 50 MB active memory where possible, startup under one second, one process, zero background services or requests, and on-demand rendering.

## Short local sample

Apple M4 Max, macOS 26.6.2, built-in Retina panel, 1512 × 982 logical pixels. Release profile with the smoke feature, two windowed surfaces, no physical external display. The sample used one process. CPU is cumulative process CPU time divided by wall time with one full core equal to 100%. RSS includes shared mappings and is not private memory.

| Observation | Result |
| --- | --- |
| Idle, seconds 4–14 | 0.01 s CPU delta (0.00 s across seconds 9–14), 73.4–77.6 MiB RSS |
| Countdown and overtime, seconds 15–32 | 0.07 s CPU in 18 s, about 0.39% of one core, 83.1–87.3 MiB RSS |
| arm64 release executable (`opt-level = "s"`, thin LTO, abort) | 7,495,216 bytes (down from 21,477,872 bytes) |
| App process to first visible window, arm64 | 743, 317, 250, 229, 229 ms, median 250 ms |
| Earlier packaged Intel Mac executable (pre-cleanup) | 22,297,280 bytes (rebuild pending) |
| First observed x64 launch under Rosetta (pre-cleanup) | 4.16 s, translation overhead possible |

Removing `gpui-component` (128 transitive crates), adding static SVG `AssetSource`, deduplicating redraws and enabling thin LTO with size optimisation cut the arm64 binary by 65%, reduced idle RSS by ~21 MiB (from 98.3 MiB) and lowered active RSS by ~14 MiB (from 98.4–101.7 MiB). Memory still exceeds the 30/50 MiB aspirational targets under GPUI's native Metal + font + accessibility stack; remaining RSS is dominated by GPUI/AppKit/Metal allocations. The launch probe measures WindowServer visibility, not first usable input or a cold boot. GPU, idle network tracing, cold startup, Intel hardware, native Windows builds and physical external reliability are unmeasured. No OnlyT result is implied.

## Windows 11 VM check after widget migration

VMPal, Windows 11 24H2 ARM64, seven logical processors, x64 emulation, one virtual display. Compared the previous desktop executable against the cargo-xwin release from 898ec5a. Both used the same 14-item practice meeting with the default operator and overlapping speaker preview. One StillTime process per run. The old executable ran first.

| Measurement | Previous | Optimised |
| --- | ---: | ---: |
| Windows x64 executable, bytes | 27,953,152 | 8,837,632 |
| Idle CPU, % of one core, before / after countdown | 3.84 / 3.32 | 2.17 / 2.57 |
| Active CPU, % of one core | 5.61 | 3.08 |
| Idle working set after reset, MiB | 92.80 | 83.76 |
| Active working set, MiB | 93.29 | 84.05 |
| Active private bytes, MiB | 47.73 | 43.34 |
| Active private working set at end, MiB | 19.21 | 14.22 |

For each build, sample idle, running and reset states for 12 seconds each. Divide the change in Get-Process TotalProcessorTime by elapsed stopwatch time. Average WorkingSet64 and PrivateMemorySize64 over 12 one-second samples. Read WorkingSetPrivate once per interval from Win32_PerfRawData_PerfProc_Process by PID. Private bytes measure committed memory and can include pages outside RAM.

In a separate run with both windows side by side, five one-second GPU Engine samples for the new process averaged 0.15% on the virtual 3D engine and peaked at 0.23%. These short observations include guest and emulation effects. CPU and total working set exceeded the targets. Repeat on the actual meeting PC before drawing conclusions about hardware performance.

## Reproduce

Run `./scripts/rehearse.sh` on macOS with the display awake. It builds the smoke feature with temporary data, waits 12 seconds, counts from 15 through overtime, hides and reopens preview, then quits. Inspect target/rehearsal.log and target/rehearsal.samples for paired values and epoch time, CPU time, RSS in KiB and PID. The test checks key readings, so a heavily delayed frame can fail it. Rebuild without smoke for real use.

Run `swiftc scripts/startup.swift -o target/startup` and `target/startup "$PWD/dist/arm64/StillTime.app/Contents/MacOS/StillTime"`. This launches a test process with temporary HOME, polls WindowServer at roughly five-millisecond intervals and terminates that process. Use a separate account for cold tests.

For a fair comparison use identical physical hardware, OS, power mode, display layout, timer length, bell and network settings. Record five first launches after separate reboots, timing from launch to visible digits and successful input with an external camera. Report median and worst separately from warm launches. Record executable and extracted package bytes. Let each app settle for a minute. Sample five minutes idle and ten active at one-second intervals, first alone and then with identical Zoom and media workloads. Repeat three times alternating application order. Include the baseline media workload with no timer.

On Windows collect process CPU time, working set, private bytes, process count and GPU Engine utilization by PID in Performance Monitor. Inspect TCP connections and disk activity in Resource Monitor. On Mac use scripts/sample-mac.sh PID 600, Activity Monitor and Instruments Metal System Trace. Inspect network traffic and child processes. Record mean CPU, median and peak memory, graphics utilization, input lag, dropped frames, stopwatch error and correct placements per ten reconnects. Keep measurement tools consistent. Follow [the physical checklist](testing.md).
