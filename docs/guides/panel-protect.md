# Panel Protect development preview

This fork aims to schedule the monitor's own maintenance at predictable
local-clock times without disabling hardware protection. This is **not yet
an automatic maintenance application**.

## Preview the policy

Run these examples without a monitor connected:

```bash
cargo run --bin msi-cli -- panel-schedule --at 10:00 --due --idle
cargo run --bin msi-cli -- panel-schedule --at 22:15 --due --idle
cargo run --bin msi-cli -- panel-schedule --at 05:45 --due --idle
```

Expected decisions: `protected_hours`, `eligible`, and `insufficient_time`.
All three examples send no USB/HID commands. To display JSON, add
`--json` before `panel-schedule`.

| Argument | Meaning | Default |
|----------|---------|---------|
| `--at HH:MM` | Simulated local clock time | Required |
| `--protected-start HH:MM` | First protected minute | 06:00 |
| `--protected-end HH:MM` | First permitted minute | 22:00 |
| `--scheduled-time HH:MM` | Fixed target start | 22:15 |
| `--minimum-window-minutes N` | Minimum time left before protected hours | 30 |
| `--due` | Simulate known maintenance due | False |
| `--idle` | Simulate known user inactivity | False |
| `--already-attempted` | Simulate a prior attempt in this maintenance window | False |

The preview rejects invalid times, empty protected intervals, scheduled times
inside protected hours, and insufficient configured buffers. It permits
catch-up after the fixed target time only within the same permitted window
and checks the remaining window length. The time-of-day calculation covers
midnight wrapping. The buffer is an editable design choice, not a measured
duration for native maintenance.

This command does not read the system clock, detect user activity, track
days or daylight-saving transitions, store settings, or run in the
background. It does not infer maintenance due from elapsed wall-clock time.

## Current transport changes

One Windows 491CQP owner observed a brightness SET that changed the display
despite an unexpected status reply. Filtering status packets and matching
GET feature codes allowed a subsequent SET acknowledgment and independent
brightness read-back. Further interleaved replies were then observed in the
GUI. This fork adds corresponding response-filter regression tests, skips
stale success acknowledgments during GET, and rejects unrelated GET replies
during SET. These tests exercise packet classification rather than USB I/O.

The GUI no longer fabricates a read-back value when the device read fails.
Brightness, contrast, sharpness and pixel shift require equal numeric
read-back after a successful SET. Composite feature verification is still
incomplete. ACK packets have no feature ID, so cross-process contention and
stale ACKs remain possible. Close other monitor-control applications before
testing and verify settings on the monitor's OSD.

Known disconnect/hang and documented timeout-risk codes `0x960`, `0x40A`,
`0x8B0` and `0x8C0` are excluded from the normal catalog and refused or
skipped by the CLI raw-read diagnostic. Raw library APIs are not made safe
by this change. Do not scan unknown feature codes.

The captured 491CQP GET dictionary identifies Protect Notice as `0xB90`
rather than Taskbar Detection. Old alarm, logo/taskbar, and boundary
composite definitions also conflict with the captured names or separate
level settings. The fork exposes these observations read-only while the
mapping and write semantics are tested. This does not alter the underlying
monitor protections.

## Protocol evidence and limits

- [MSI 491CQP product overview](https://www.msi.com/Monitor/MPG-491CQP-QD-OLED/Overview):
  MSI describes an updated 24-hour refresh interval and native standby
  or power-off maintenance.
- [MSI OLED Care guidance](https://www.msi.com/support/technical_details/MNT_OLED_Care):
  manufacturer guidance on manual refresh and protection notifications.
- [491CQP captured commands](../research/data/wireshark-captured-commands.csv):
  GET evidence for Protect Notice and OLED settings.
- [MonControl's reminder codec](https://github.com/gcnwm/moncontrol/blob/main/crates/moncontrol-protocol/src/models/mpg322ur_x24/reminder.rs):
  documents matching status packet framing on a **different** MSI model.
- [MonControl HID implementation](https://github.com/gcnwm/moncontrol/blob/main/crates/moncontrol-hid/src/lib.rs):
  documents a manual short maintenance trigger for its supported model,
  not a confirmed MPG 491CQP trigger.

The command that starts maintenance, usage counter/reset, reminder event
mapping, and permissible postponement commands are not verified for the
491CQP in this fork. Do not replay commands from another monitor model.
The firmware can still interrupt normal use independently of host software.

## Development and release milestones

- [x] Reproduce interleaved responses and implement bounded filtering.
- [x] Add packet classification and offline scheduling policy tests.
- [x] Remove misleading controls from normal writable feature catalog.
- [ ] Run complete Rust formatting, lint and test suite on CI.
- [ ] Verify fixes on the 491CQP with physical OSD read-back.
- [ ] Capture an authorized native short-refresh action on the exact model.
- [ ] Verify actual completion using the monitor's own maintenance information.
- [ ] Confirm reminder and permitted postponement semantics on each supported
  firmware; never suppress a mandatory maintenance event to fake a protected
  period.
- [ ] Implement clock, time-zone and daylight-saving handling, persisted
  attempt state, wake/resume behavior, opt-in automation and logs.
- [ ] Add GUI schedule settings and Windows background operation.
- [ ] Exercise missed windows, long meetings, disconnected monitor, sleep,
  restart and the case of usage for just one hour each day.
- [ ] Publish tested source/binary release with compatibility matrix.

No timed refresh is sent by the current preview. Native Pixel Shift and
Panel Protect remain in effect. Manual refresh should be performed through
the manufacturer's supported interface until the exact command is verified.

## Reporting hardware observations

Include the model, firmware version seen in the OSD, Windows version,
expected change, actual OSD result, and relevant sanitized USB/HID
messages. Remove serial numbers, local paths, account names and other
personal information. Do not upload unfiltered USB traffic, firmware
images or binary captures to the repository.
