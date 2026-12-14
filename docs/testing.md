# Rehearsal checklist

Use a non-live session, an independent stopwatch and a backup timer. Record commit, OS, driver, displays, adapter, scaling, power mode and each result. Stop if media is disrupted. Never share private schedules or meeting recordings.

## Operator checks on each platform

- [ ] Start with networking disconnected, using a standard user account without development tools. Confirm one process, no console on Windows and no prompts for network access. Try launching twice.
- [ ] Set meeting slots, reopen, verify the selected local date. Import example.json. Verify an untimed item blanks output. Edit a title, reorder, add local needs and a visit item. Save the meeting, import again, confirm local edits survive and restore the source. Try an invalid file.
- [ ] Start 20 seconds. Compare both windows and stopwatch. Pause for five seconds, resume, add and subtract a minute. Verify amber threshold, zero and red count-up. Try the bell once before the meeting with audio routed safely. Test silent mode.
- [ ] Exercise dark/light, keyboard navigation, screen readers, long titles and large fonts. Check settings and editor at the smallest usable window size. Check input focus after moving between forms.
- [ ] Restart with speaker visible, then hidden. Verify saved geometry and schedule. Force-terminate a test instance after a save and reopen. Expect an intact old or new file and idle timer. Back up test data, corrupt JSON and confirm recovery and diagnostic log.
- [ ] Sleep and resume during a test countdown. Compare elapsed time. Record any difference and reset before use.

## Physical display matrix

- [ ] Windows x64, including older Intel integrated graphics. Extract ZIP on a clean PC. Check missing runtime DLLs, Direct3D startup, taskbar coverage and 100%, 125%, 150% and mixed DPI.
- [ ] Apple Silicon and Intel Macs. Verify separate Spaces, Dock and menu bar coverage, Retina and non-Retina combinations, and return from fullscreen.
- [ ] Use three extended displays. Keep Zoom on one, media on another and route the timer only to the speaker screen. Check HDMI, DisplayPort and a USB display adapter where available. Try monitors above and left of primary. Verify cursor hiding and no loss of operator input focus.
- [ ] Launch with the saved screen absent. Never accept fullscreen on the operator. Disconnect and reconnect during countdown. Check for a transient OS move, wrong monitor, frozen display or duplicate. Reorder monitors and retry 10 times. Verify manual recovery via Hide speaker and Display.
- [ ] Run a full rehearsal with Zoom camera and screen sharing, then 1080p media playback, then both together. Check audio dropouts, dropped frames, CPU, GPU and timing against a stopwatch. Test the backup procedure.

## Locally observed

Apple Silicon, one built-in panel. Edited and saved an extra practice assignment, saw it after restart, and used Start, Pause and Next. Found a reentrant close panic and stalled frame delivery, then fixed both. The release-mode rehearsal subsequently observed matching operator and speaker readings through zero and overtime and successfully closed and reopened output. The Intel binary opened under Rosetta. These observations do not mark the physical matrix complete.

### VMPal rehearsal, 14 December 2026

Windows 11 ARM64 24H2 build 26100.4349, VMPal VirtIO GPU 3D driver 100.6.101.58119, one virtual display at 1512 × 949 logical pixels. Ran the x64 release from File Explorer as a standard user. The guest had no Cargo or fxc on PATH. The executable used the Windows GUI subsystem. The four timer tests and eight offline integration tests also passed as Windows x64 executables in this VM.

- Applied a custom 18-second countdown. The two windows showed matching amber 00:09 readings.
- Paused at 00:03, confirmed the value held and resumed. Observed overtime, hid and reopened the preview and confirmed matching +00:08 readings. Reset restored 05:00.
- Simulated a missing saved monitor with a nonexistent display UUID and visibility enabled. One operator window opened with an unavailable-display warning. Restored the original settings and relaunched from Explorer.
- No physical hot-plug, extended fullscreen, mixed DPI, x64 hardware, Zoom or playback measurements were performed. A VM launch does not qualify the native Windows build pipeline.

For this cross-build the guest compiled GPUI 0.3.0's unmodified shaders.hlsl with D3DCompileFromFile from the Windows system compiler, using the same eight module names, vertex and fragment entry points, vs_4_1 and ps_4_1 targets and optimisation level 3 as the renderer build script. The 16 compiled shader objects were supplied via GPUI_SHADERS_DIR to cargo-xwin on the Mac with static CRT enabled. Use the native Windows packaging script for distribution builds.

### Compact operator regression

Start a short countdown with speaker preview. Drag the operator to minimum width and height while running. Check the assignment, visibility button, navigation, pause/resume and reset. Watch the amber digits change to red overtime without clipping. Increase height to 256 logical pixels and set a duration. At 480 high verify the scrollable list below the timer. At 650 wide check side-by-side assignments. Check the split toolbar at 650 × 540 and full toolbar at 900 × 580. With the timer running, hide and restore the schedule. Pin the operator, focus another overlapping app and confirm the timer stays visible. Unpin and check normal stacking. Verify a fresh launch starts unpinned. Repeat with long titles, untimed items and hour-long durations. Close at minimum size, reopen and check placement. Repeat at each room display scale with Zoom and JW Library visible.

### Optimised x64 rehearsal on VMPal

The release from 898ec5a was cross-built with the existing guest-compiled shaders. Verified SHA-256 of the desktop executable against the Mac build. All 19 Windows tests passed in the guest. Ran the release with `--practice`, opened, hid and reopened the speaker, entered 00:15 using Ctrl+A and keyboard input, paused and resumed, and observed matching amber countdown and red +00:01 overtime. Reset and moved to an untimed song, which blanked the speaker. Checked Start and Pause at minimum size and restored the snapped split layout. The test used one virtual monitor and windowed preview. Physical fullscreen, hot-plug and live media workloads remain open.

## Schedule editing in practice mode

- [ ] Run `cargo run -- --practice`. Edit multiple rows using Tab and Shift+Tab past the viewport. Try 5, 5:30 and 0. Check the total and confirm 5:75 blocks saving and identifies the row.
- [ ] Add an assignment, change details, reorder, remove and undo. Check that edits follow the row. Resize to 260 × 200 and scroll through the editor, then enlarge it.
- [ ] Start a one-time countdown, edit a different row, move the active row, then apply for this session. Verify both windows continue without a restart. Repeat while paused. Check that the active duration and removal stay locked until reset.
- [ ] In Set time, press Escape to discard and Enter to apply. Reset should restore the scheduled duration.
- [ ] Click an upcoming title in the timer sidebar during a countdown. Type a replacement, Tab to the duration and enter 5. Verify the total, then press Enter. Check that the current assignment and countdown are unchanged. Verify Escape cancels, number buttons select, and adding a row at the bottom scrolls it into view. Reopen the meeting and verify the saved edit. Check **••• → Manage assignments** for bulk edits. In a normal test profile, restart the app and verify edits only affect the selected meeting. Practice data expires on exit.
