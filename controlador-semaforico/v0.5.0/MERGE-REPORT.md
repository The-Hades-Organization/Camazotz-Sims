# Merge report: controlador-semaforico v0.5.0

v0.5.0 is one crate built from two lines:

- `estado`: the stateful model and the measured signal engine;
- `v0.4.1-dev`: the operations layer.

The crate depends on Camazotz `5c0112e`. Where the two disagreed, the behaviour measured on the reference device
(BEHAVIOR.md, runs r1–r4) decided. `estado/` was removed and stays in git history, with REPORT-A and REPORT-B.
`v0.4.1-dev/` is unchanged.

## What came from each side

From `estado` (the base, unchanged unless noted below):

- Per-instance model, as before:
  - shared `Arc<Baseline>`;
  - copy-on-write overlay;
  - instances created lazily on the first request;
  - no timer or task per instance.
- Rev 01 framing, including the 501 length quirk and the wrong-password echo.
- Whole-record `PUT` replacement in the template's shape.
- The event log with virtual detector-health bursts.
- The per-instance clock.
- `MeasuredEngine`:
  - safe mode and startup;
  - stage intervals;
  - coordination with correction;
  - the periodic schedule;
  - forced and emergency plans;
  - manual hold;
  - the 650 guard.
- All 72 tests and the r4 replay.

From `v0.4.1-dev`, ported onto that model:

- `--state-dir` persistence:
  - one file per serial, `controller-<serial>.state.json`;
  - it holds overlay documents, the event log with the last Id, and the clock sources;
  - forcing and emergency are re-armed from the stored documents at boot;
  - the engine itself is not persisted: it is rebuilt from time and the stored documents.
- `--password-file`, `CTL_SERIALS`, `CTL_START_SAFE_MODE`, `CTL_TRAFFIC_SCALE`, `CTL_FAULTS`.
  - Faults show in `/Cabinet/State` and `/ControllerHealth`.
  - They log events 841 and 1000 at boot.
  - A faulty green does not light the read lamp, and a faulty detector shows `CS 4`/`FS 1` and `F` in the health mask.
- Colour-coherent synthetic detectors (`traffic.rs`):
  - green flow, red queue, sparse otherwise, short pedestrian pulses;
  - detector-to-group mapping by `/DetectorGroups`, round robin over VC1's groups;
  - colours come from a new engine `timeline`, rebuilt from the last 16 finished stages each VC now records;
  - output shapes stay the measured ones (`LS 1`, `Connected 255`, `v=1;t=;n=;h=;` raw text, 5 s boot window).
- Frame revision 03 (XOR with the big-endian CRC32), decoded and answered in the same revision.
- Lamp codes:
  - pedestrian;
  - 0 flashing yellow;
  - 1/66/76 red;
  - 2/5 change;
  - 65/75 green;
  - 128–255 custom.
- Schedule extensions:
  - `EnableManualPlan`/`ManualPlanId`;
  - `ScheduleEvents` with start and end.
  - The order of precedence is manual > scheduled event > periodic > default.
- DST: `CurrentDSTAdjustment` is added to the timezone.
- Plan normalization on POST and PUT: `Duration` and `CycleTime` are recomputed from the used intervals. The five
  recorded plans already satisfy it, so re-writing them is a no-op (tested).
- Error envelopes for cases the device never showed:
  - limit 400;
  - non-object create 400;
  - remove missing item or running plan 403;
  - remove last user 400;
  - lockout 831.
- Extra routes, behind `CTL_EXTRA_ROUTES`:
  - `/Histories/Commands`;
  - synthetic `/DetectorData`;
  - `/DetectorRaw/{5s,10s,30s}`;
  - `/Events`, `/Events/EventList`;
  - `/RealTime/TrafficPlans`;
  - aggregated `/CriticalConfig`.
- `spec.json`: fields 17, 19, 21 and 22 of `to_device.key_002` are volatile.

## Conflicts and how they were settled

| Topic | v0.4.1-dev | estado | v0.5.0 (source) |
|---|---|---|---|
| Unknown route | 404 | 501 with the length quirk | 501 (BEHAVIOR.md §7, r2) |
| Wrong credentials | 600 | echo of the request | echo (r1 frames 5537/5538) |
| Login lockout | always on, 5 tries | none | off by default (stored `MaxRetries` 0); opt-in `CTL_LOGIN_RETRIES` |
| Empty credentials | only `GET /Device`, `/GPS`, `/BaseController` | accepted everywhere | v0.4.1-dev rule: echo elsewhere. Unmeasured outside the handshake; the handshake itself is §7 |
| PUT semantics | merge | whole-record replace | replace (r1 seq 1197–1203, §5) |
| PUT on clock source 1 | moves the clock | does not move the main clock | does not (r4 clock-src1) |
| `PUT /RealTimeControls` | real-time plan override | accepted, no effect | accepted, no effect (r4); override dropped |
| `/Histories/Commands` | served | 501 | 501; served only under `CTL_EXTRA_ROUTES` |
| `/DetectorData` | synthetic aggregates | stored zeros | zeros (r2#10); synthetic only under the flag |
| Events 251/252/253 on plan CRUD | logged | not logged | not logged (r1 CRUD logged none) |
| `ForceOffMode`, `IsPlanForcingWeak` | extra fields | absent | absent (not in the measured shape) |
| `BaseController.State.Mode` | 0/1 | 0 safe, 2 otherwise | 0/2 (§2) |
| `HealthCheckup` | now, rounded | boot epoch | boot epoch (r2) |
| `CurrentState.SourceOk` | true | false until set | false until set (r2) |
| Forcing expiry | `ForcedPlanId` 0, 775 with P=0 | keeps the id, 775 with P = plan | estado (r4) |
| Plan PUT addressing | URL | body `Id` | body `Id` (r1) |
| `RealTime/Detectors.Connected` | bitmask | 255 per used slot | 255 (§6) |
| `DetectorStates.LS` | — | 1 on configured channels | 1 (r1) |
| `AnalogRead` | 150 | zeros | zeros (recorded) |
| VC mode 1 | — | from used groups | estado (§2) |
| "First plan" fallback when no schedule matches | yes | default plan only | dropped (§2.4) |
| Startup timing | own | measured | estado (§2.5) |
| Start profile | running | recorded safe mode | **binary** starts running (v0.4.1-dev decision, r4 free-run configuration: `ForceSafeMode` false, G1↔G2 conflict if the table is empty, VC1 manual control off); `CTL_START_SAFE_MODE=1` gives the recorded device. The library default (`Config::default()`) is the recorded safe mode, and the tests use it |
| State file | `controller-<serial>.json`, config tree | none | new `controller-<serial>.state.json` with format tag; v0.4.1-dev files are not read |

## Tests

`cargo test`: 89 tests pass (72 from estado, 17 new). `cargo clippy --all-targets -- -D warnings` and `cargo fmt
--check` are clean.

- Unit (37):
  - lamp-code mapping;
  - schedule precedence with manual and scheduled events;
  - event-log restore after reboot;
  - rev 03 round trip;
  - traffic: green flow vs red queue, scale 0 and faults, 5 s boot window, raw delta, aggregates;
  - config parsing.
- `tests/merged.rs` (9, new), with the BEHAVIOR.md point each test fixes:
  - running profile: G1/G2 alternate, never both green, mode 2;
  - rev 03 through `Device::handle`;
  - empty credentials: handshake only, echo elsewhere (§7);
  - lockout off by default, 831 with `CTL_LOGIN_RETRIES`;
  - injected faults;
  - extra routes: 501 by default (§7), served with the flag;
  - plan normalization: recorded plans round-trip unchanged (r1);
  - error envelopes;
  - `--state-dir` reboot: writes and event Ids continue.
- `tests/api.rs` (19), `tests/engine.rs` (22), `tests/e2e.rs` (1): estado's suites, unchanged apart from the
  `identities` signature.
- `tests/replay.rs`: r4 replay. Its default path pointed one level too high for the new layout and the test was
  silently skipping; it is fixed. The result is identical to estado's on the same run: 3466 colour samples, 224 at
  boundaries, 41 sync-second, 210 real. All 210 real mismatches are in the setpoint, emergency and clock phases, the
  same gaps estado had. Free, forced and unforced phases have none.

The v0.4.1-dev tests are covered as follows:

- Ported as the cases above: rev 01/03 framing, starting in the running profile, detector raw format and delta, green
  flows and red queues, faults, extra routes, and error envelopes.
- Not ported: v0.4.1-dev tests that asserted its side of a conflict (404, 600, merge PUT, clock source moving the
  clock, forcing expiry with id 0). estado's suites assert the measured behaviour for each of these.
- Covered by estado's engine tests: safe mode, plan forcing, schedule, coordination offset.
- Not ported: v0.4.1-dev's own tests for special demands and the command-history content. The routes exist; only
  the shape of `/Histories/Commands` is tested.

## Open gaps

- v0.4.1-dev state files are not read: a fleet that ran v0.4.1-dev with `--state-dir` starts fresh.
- Revision 03 is tested only in unit and in-process tests, never against a real central.
- Detectors and `/Histories/Commands` see only the last 16 stages of each VC. After a long idle gap, history before the
  last cycle reads as flashing.
- r4 setpoint and AdvanceStage phases and emergency-off coordination still diverge (unchanged from estado).
- Empty credentials outside the handshake, the 400/403/831 messages, plan normalization and the extra routes are
  v0.4.1-dev choices the reference device was never seen exercising.
- The parity runner must set `CTL_START_SAFE_MODE=1` to compare against the recorded safe-mode device; the binary
  default is the running profile.
- `medida/` is empty: parity and resource measurements are still to be done.

STATUS: DONE
