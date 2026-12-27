# Panel Protect development preview

This fork aims to schedule the monitor's own maintenance at predictable
local-clock times without disabling hardware protection. This is **not yet
an automatic maintenance application**.

## Preview the policy

### Desktop GUI

Open **Panel Protect** in the sidebar, or search for `schedule` from the
feature list. The OLED category also links to this page. The page is
available even without a connected monitor.

- Edit the protected start/end times, daily target and minimum remaining
  maintenance window. The policy validates these before saving.
- **Save schedule** stores validated local preferences in
  `panel-schedule.json` in the same per-user configuration directory as the
  theme. Reopen the page or app to load them again. Invalid settings cannot
  be saved; file errors are displayed.
- **Restore defaults** changes the draft to 06:00–22:00 protected hours,
  22:15 target and 30-minute buffer. Save to keep the restored values.
- The **Test scheduling policy** section evaluates the current draft using
  the selected simulated time, maintenance due, idle and prior-attempt
  inputs. It uses the same policy as the CLI. It does not detect real user
  activity or read the maintenance status.

There is no automatic start switch or maintenance trigger. Saving does not
activate a background job, change the monitor's settings, or stop native
firmware interruptions. The CLI preview still accepts its own explicit
arguments rather than reading GUI preferences.

Suggested Windows smoke test: open the sidebar page; save a changed target;
close and reopen it; search for `schedule`; simulate 10:00 with due and idle
checked (blocked), 22:15 with the defaults and due and idle checked
(eligible), and 05:45 (insufficient time). Verify a target inside protected
hours disables Save. These are offline checks only.

### Command line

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

## Hardware observation: 491CQP, Windows, firmware response 30

A test of the development fork successfully returned the following sanitized
command and response (report ID 0x01 omitted):

```text
GET  5800;90
REPLY 5b00;90001
protect_notice = 1
```

The owner's Gaming Intelligence OLED Care page showed **Usage 24 hrs** as
the selected Protect Notice mode and a dedicated **Panel Protect** button.
This is evidence for interpreting value 1 as the 24-hour notice mode on
this tested firmware (reported by the CLI as 3.0). The other value mappings
and writes remain unverified. The offline scheduler also compiled and ran
on this Windows system; the simulated 22:15 eligible example passed.

### Next hardware capture

Capture only the monitor's USB controller traffic
(VID 1462, PID 3FA4), not the keyboard, mouse, USB hub, or network traffic.
Use [USBPcap with Wireshark](https://desowin.org/usbpcap/tour.html)
to record a short baseline, then one intentional use of the official
Panel Protect button when the display can be unavailable. Allow native
maintenance to complete. Review the monitor's maintenance information
before and after. Do not publish an unfiltered capture or serial numbers.

A button being visible is not proof that a guessed USB command will start
maintenance. Identify the outgoing request and relevant response in the
capture before implementing an opt-in command, and independently verify
the monitor's actual start and completion.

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
- [x] Add GUI schedule preferences and offline policy preview.
- [ ] Verify the GUI on Windows; implement background operation.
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
