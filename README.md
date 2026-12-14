# StillTime

A native, offline meeting timer for a volunteer operating media and Zoom on the same computer. The operator manages assignments while a separate screen shows only time. No account, network requests, software updater or background service.

StillTime is an independent, community-developed open-source project. It is not affiliated with, endorsed by, or officially supported by Jehovah's Witnesses or the Watch Tower Bible and Tract Society.

**Evaluation build.** Apple Silicon has been exercised locally. Intel macOS has been cross-compiled. The portable x64 app ran on Windows 11 ARM64 under VMPal emulation. Physical x64 hardware still needs testing. Validate your displays before relying on it during a meeting. Keep a backup timer.

## Installation

Verify the ZIP against the accompanying SHA-256 checksum from a trusted source. On Windows use `Get-FileHash .\stilltime-windows-x64.zip` in PowerShell. On macOS use `shasum -a 256 stilltime-macos-arm64.zip`, substituting x64 on Intel.

- **Windows**. Extract the portable ZIP to a writable user folder and open StillTime.exe. Target a current 64-bit Windows PC with Direct3D 11 and up-to-date graphics drivers. The package requests static MSVC runtime linking. Confirm dependencies on a clean machine. No developer tools or administrator privileges should be needed. Unsigned builds may trigger SmartScreen or be blocked by local policy. Verify provenance with the computer administrator.
- **macOS**. Extract the arm64 or x64 ZIP and move StillTime.app to Applications. A Metal-capable Mac is required. The local signature is ad hoc. There is no Developer ID or Apple notarisation, so Gatekeeper may block downloads. Use a trusted local build or an approved signed distribution. Do not disable system protections.

## Set up before the meeting

1. Open **Settings**, choose theme and optional system bell, then enter your language code, weekday and local start time. Monday is 1. For example, enter `3 19:00` for Wednesday at 7 pm. Use six-digit RGB colours. Press **Apply**. Theme and bell switches take effect immediately. Language is schedule metadata. The interface is in English.
2. Click the meeting date and choose **Automatic** to re-evaluate the times, or enter a date and select Midweek, Weekend or Custom. On launch the closest upcoming meeting is selected, including meetings started in the last three hours. The starter is a single local five-minute placeholder. No official programme is supplied.
3. Click a title or duration in the schedule to edit it beside the timer. Use **+ Add assignment** at the end of the list for a new part. Type `5` for five minutes, `5:30` for five minutes and thirty seconds, or `0` for untimed. Tab moves between fields. The total updates as you type. Press Enter or **Save** to keep changes for the selected meeting. Other dates are unchanged. Escape or **Cancel** discards the edit. Practice mode keeps its own temporary data until you close the app. A running or paused assignment keeps its duration until reset.
4. In system display settings choose **Extend**, with mirroring off. Keep StillTime on the operator monitor. Choose **Display** and select the speaker screen. Match its dimensions and verify the physical output. Screen numbers may differ from OS labels. **Windowed preview** works with one screen. Hide the speaker before changing cables. Visibility and the selected monitor are remembered. If a display goes missing, reconnect or reselect it. Move the operator before targeting its screen.
5. Click the number or check mark beside an assignment to select it, then press **Start**. Use **Pause**, **Resume**, **± 1 min** or **Set time** as needed. For a one-time duration, type minutes or m:ss and press Enter to apply or Escape to cancel. **Reset** returns to the scheduled duration. The final minute is amber by default. At zero the display turns red and counts up with a plus sign. The bell is off by default. **Next** loads the next item without starting it. Leaving a started or untimed item marks it with a tick. Untimed items blank the speaker digits.

## Make room for Zoom and JW Library

Drag a corner of the operator window down to 260 × 200 logical pixels, plus the system frame. The compact view keeps the assignment, speaker visibility, countdown, previous, start/pause, reset and next controls. Hover over an icon for its name. Resizing leaves the running timer and speaker output alone.

Make the window taller to reveal time adjustments and then a scrollable schedule. Widen it to put the schedule alongside the timer. At 650 × 540 the split layout groups controls around the timer and shows a compact toolbar with settings, display and meeting controls. At 900 × 580 the full layout adds toolbar labels and meeting sections. StillTime remembers the window size and position when the same monitor is available.

Use the sidebar icon to hide or restore the schedule. Use the pin to keep the operator above ordinary windows while you work in another app. Both choices reset at launch. Pinning leaves the speaker window alone.

To try a 14-item sample without touching your settings, launch `StillTime.exe --practice` on Windows or `open -n -a StillTime --args --practice` on macOS. Practice uses a temporary folder. Closing it discards changes. The example is for rehearsal only.

## Manage several assignments

Choose **••• → Manage assignments** beside the meeting heading to edit the whole list. Use the arrows to reorder, **×** to remove, and **Undo remove** to recover the last removal. **Details** opens section, notes, warning and bell settings. Choose **••• → Save as template** to keep a reusable copy. **Save as default** is available under **•••** in the bulk editor.

## Bring your own schedule

Choose the meeting and **Import JSON or XML**. See [practice JSON](docs/example.json). JSON uses its own kind, language, source and ISO date. A null date denotes a default. Use distinct nonempty IDs, 1–200 items, seconds from 0 to 86400, and optional section, notes, warning seconds and bell boolean. Files are limited to 1 MiB. OnlyT meeting XML reads item name, duration, section, closing and bell into the open meeting date. Count-up, editable and persist flags are ignored. Only import material you have permission to use.

A refresh replaces the cached source for that type and date. Local overrides at that scope stay in force. **••• → Restore original** removes the chosen override after confirmation. Duplicate a copy first to keep both. Dated schedules take priority over defaults. See [source research](docs/decisions.md).

**Settings → Open data folder** locates stilltime.json, session.lock and local diagnostics. Close StillTime before backing up or replacing files. Invalid settings are preserved as recovered files. A second process using the same folder exits. Timer progress intentionally starts fresh after restart.

## Build from source

Install rustup with Rust 1.100.1 and the native toolchain. Use Xcode command-line tools on macOS. On Windows use the x64 MSVC environment with Visual Studio C++ Build Tools and Windows SDK including fxc.exe. From the repository root run the following.

```sh
rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy
cargo run --release --locked
cargo test --locked
cargo install cargo-bundle-licenses --version 5.0.0 --locked
```

For Windows run `cargo build --release --locked` for target/release/stilltime.exe or `.\scripts\windows.ps1` in PowerShell for the portable ZIP. On macOS run `./scripts/macos.sh`. Packages and hashes appear under dist. Build on each native architecture for distribution. CI runs the same checks and packages. Pushing a matching version tag invokes publication. Review licences, signing and physical test results first.

[Architecture](docs/architecture.md) · [Rehearsal](docs/testing.md) · [Performance](docs/performance.md) · [Contributing](CONTRIBUTING.md) · [MIT licence](LICENSE)

## Download website

See the [website guide](docs/website.md) for local previews, verified download bundles and manual GitHub Pages deployment.
