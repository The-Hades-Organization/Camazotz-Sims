# Report A: stateful device foundation

The crate no longer replays. Every request frame goes into a device model that parses it, answers from per-instance
state and persists writes. The Camazotz simulator still owns transport, identity, sessions and timing; the hooks hand
each frame to the model and replace the reply. The signal engine is a seam (`Engine` trait) whose only implementation
today is the measured safe-mode behaviour.

## What was built

- **Frames**: rev 01 request parsing (split and pipelined frames are reassembled per instance) and reply building as the
  device does it: origin = serial, destination = request origin, method/URL/login/password echoed, ackId echoed, 5-digit
  CLEN, device local date and time, the 501 length quirk, and the wrong-password echo.
- **Store**: one immutable `Arc<Baseline>` shared by every instance, parsed once, with the serialized bytes of each
  document cached. Each instance holds only an overlay of the documents it changed (`HashMap<path, Option<Arc<Doc>>>`,
  copy on write, `None` = deleted). Writes go through `conform`, which replaces the whole record in the shape of the
  existing one: template key order, fixed array lengths, missing or mistyped fields zeroed, fixed-width strings padded to
  their byte width (empty → `" "`).
- **API**: GET/POST/PUT/DELETE over every path in BEHAVIOR.md §1 with the observed semantics (list below).
- **Events**: 1000-entry ring, `/Events/LastEvent`, `/Events/{offset}/{n}` newest first. Boot burst (632, 102, 100),
  611 on every new session, 613 on `PUT /Network`, 843/844 on cabinet light changes, 760/761/201 on safe-mode changes.
  Detector health bursts (8 × 903, then 2 × 901 one second later, every 5 s) are virtual: computed from the time since
  boot, never stored, with Ids interleaved in time order with the stored events.
- **Clock**: UTC = host clock + per-instance offset (a `None` box until the first clock write), local = UTC +
  `Clock/Config.TimezoneOffset`. `PUT /Clock/State/Sources/{1..4}` sets the clock and the source; id 0 → 400.
- **Dynamic reads**: `/DetectorStates`, `/RealTime/Detectors`, `/ModuleStates`, `/DetectorRaw/latest` (delta: a read
  consumes the samples since the previous one), `/HealthCheckup` (boot epoch). All computed on read from the time since
  boot and the instance number; configured channels come from `DetectorConfigs` (`CFG.T != 0`, the 14 observed).
- **Engine seam**: `Engine` trait called by `/RealTime*`, `/SignalGroupsStates`, `/VirtualControllers/*/State`,
  PlanForcing (read and write), Strategy, EmergencyPlan, `PUT /RealTimeControls`, the BaseController safe-mode write and
  every config write the engine reads (`on_config_written`). Per-instance engine data lives in `EngineState`.
  `SafeModeEngine` implements §2.1: flashing yellow at 1 Hz / 50% on the enabled groups, free-running phase per instance,
  lamps all-on feedback, all-off and disconnected for the first 1.5 s after boot, `RealTime` all zero except
  `UTCTimestamp`, VC1 Mode 2 and the rest Mode 1, `ForcedPlanRunningTime` counting seconds since the forcing PUT.

### Write semantics implemented

| Case | Behaviour | Source |
|---|---|---|
| Any successful write | `{"message":"Sucesso", "statusCode":200}` exactly | §1 |
| PUT on a record | whole-record replacement in the stored shape | §1, r1 seq 2833 |
| POST TrafficPlans / DetectorGroups / Users / PeriodicEvents / ScheduleEvents | lowest free id, body Id ignored, reply `{"message":"Sucesso","id":N, "statusCode":200}` | r1 seq 1313, 1324 |
| PUT TrafficPlans | addressed by body `Id` | r1 seq 1315 |
| PUT DetectorGroups (also Users, Periodic/ScheduleEvents) | addressed by URL | r1 seq 1325 |
| Missing TrafficPlan (also missing user/event item) | 200 `[]` | r2#58 |
| Deleted DetectorGroup | zeroed slot `{Id:0, Description:" ", …}`; the list always has 99 slots | r1 seq 1331 |
| PeriodicEvents POST, same weekdays and time | 805 | r1 seq 1318 |
| Users POST, same Username | 832 | r1 seq 1336 |
| SpecialDemands body VC ≠ URL VC | 780, not applied | r1 seq 1221 |
| VC outside 1–4 | 601 | r1 seq 2830 |
| PUT RetainFault, PUT DetectorImportanceConfig | always 400 `Não foi possível editar` | r1 seq 1212–1230 |
| GreenConflictTable PUT | no validation | r1 seq 2832, 2836 |
| Unknown path, PowerInfo, RealTimeControls GET, Histories, Map, FaultDetectionSensitivity, POST on a singleton, DELETE on a singleton, GET Clock/State/Sources/* | 501 with the exact body and the CLEN 00050 quirk | r2#14, 51, 54–57, 63, 64 |
| Wrong credentials | echo of the request frame with an empty body | r1 frames 5537/5538 |
| Empty credentials | answered normally on every path | §7 (handshake) |
| `PUT /Network` | 200, event 613, session dropped; 611 when the next session opens | r1 seq 1261–1266 |

## Module map

| File | Contents |
|---|---|
| `src/frame.rs` | request parser, reply builder, 501 quirk, auth echo, a request builder for tests |
| `src/store.rs` | `Baseline`, `Doc` (value + cached wire bytes), `Overlay`, `conform`, padding rules |
| `src/api.rs` | routing and handlers for GET/POST/PUT/DELETE, auth check |
| `src/events.rs` | event ring, virtual health bursts, message catalogue |
| `src/clock.rs` | civil time conversion, per-instance clock, `/Clock/State` |
| `src/dynamic.rs` | detector, module and raw-sample reads |
| `src/engine.rs` | `Engine` trait, `EngineState`, `SafeModeEngine` |
| `src/device.rs` | `Device` (shared part + lazily created instances), `Instance`, `Cx`, frame reassembly, session tracking |
| `src/hooks.rs` | `DeviceHooks`: `before_respond` and `answer_unknown` call the model; `PUT /Network` drop |
| `src/lib.rs` | embedded baseline/spec/recording, model string from the recording, identities from the CLI options |
| `baseline.json` | initial documents, one per canonical path (63) |
| `tools/make_baseline.py` | regenerates `baseline.json` (inputs: first successful read per path in r1 and r2, r1 storage before the run) |

Memory layout: `Device` holds a `Vec<OnceLock<Mutex<Instance>>>`; an instance is created on its first request. An
untouched instance costs its struct, an empty `HashMap` and three boot events. Nothing runs per instance between
requests: no task, no timer.

## Deviations from BEHAVIOR.md and why

1. **Garbage on mistyped or missing fields.** The device stores uninitialised memory (e.g. a 3–5 byte Description);
   the model writes zero, `false` or `" "`. Reproducing memory garbage has no fidelity value and makes tests
   nondeterministic. Garbage that arrives in a body (unused plan stages) is kept and replayed, as observed.
2. **GreenConflictTable odd parse.** A 2×2 body left the device with 8 rows of `T T T T T T F F`; the model fills the
   given cells and zeroes the rest. The device parser is not understood (§10 gap 10).
3. **Health burst content is fixed**: 8 × 903 and 2 × 901 (S1C1, S4C3) per 5 s, so that Ids can be computed without
   storing the bursts. The device varies the 901 count (1–8) with traffic.
4. **Event history starts empty.** The stored history of the target (Ids up to 443) is not shipped; Ids start at 1
   with the boot burst. The 102 timestamp ("last time alive") is a fictitious earlier time.
5. **DetectorRaw** sample rate (10 Hz), the repeat of the `h=` mask every 50 samples and the delta semantics are
   assumptions (only one read was observed, §10 gap 7).
6. **Detector, module values** are pseudo-random and deterministic per instance and time, not traffic driven.
7. **Users**: a PUT without `Password` keeps the old password (unobserved; avoids locking the user out). Empty
   credentials are accepted on every path (only the handshake was observed, §10 gap 9).
8. **Clock source write** sets the clock to `CurrentUTCEpoch` and records the source; no event, no source switch
   (unobserved, §10 gap 4). DST is not applied (it was off).
9. **`/Clock/State/Sources/{id}` GET** returns 501 for every id; only id 0 was observed.
10. **`PUT /RealTimeControls`** is accepted without effect; the engine unit decides.
11. **Safe-mode off** logs 761, and 201 + 760 when the conflict table is empty (stored history). With a non-empty table
    the stub only logs 761 and keeps flashing: running a plan is unit B.
12. **Auto-expiry of plan forcing** is not modelled (not observed).
13. **501 stale bytes**: the two bytes after the body are the request ackId (the device's are leftovers that vary).
14. **Model string**: the baseline leaves `/Device.Model` empty and fills it at start from the `/Device` reply in the
    embedded recording, so no model name is written by hand. `/Defines` keeps the device's exact bus key names, as §1
    asks; one of them contains a product-line prefix. It is device data in the same repository as the recording, which
    already carries it.
15. **spec.json** was extended with request types `to_device.key_001` and `to_device.key_003` (copies of `key_000`
    with op codes 001/003). Without them the simulator holds a POST or DELETE frame until more bytes arrive (see below);
    `emit simulator` would drop them on regeneration.

## What the hooks API could not express (candidate Camazotz changes)

1. **Close right after the reply.** There is no `ReplyEdit::close()`. The model upgrades the connection to a handler
   that closes on the next bytes, so the drop happens at the central's next request instead of immediately, and the
   redial delay is the simulator's backoff (1 s first) rather than the observed 1.03 s. A `close_after_reply` edit
   and a configurable redial delay would make it exact.
2. **Framing of unknown request types.** A request whose type the spec does not know is held as `Incomplete` until the
   buffer reaches the longest known request signature (about 4.3 KB here), so a short POST/DELETE waits for the next
   request and both are answered together. Workaround: the two types added to `spec.json`. A fallback to the spec's
   own delimiter/size rule for unknown types (or a hook that frames) would remove the need.
3. **Instance identity in hooks.** `Call` carries the instance number but not its serial or MAC. The model learns the
   serial from the ORIGIN field of the first replay draft and recomputes identities from the CLI options with the
   public `Identity` API. Exposing the instance's `Identity` on `Call` would remove the duplication.
4. **Session open per instance.** `SessionOpened` has no instance number, so 611 is logged on the first request of a
   new session instead of at connect time.
5. **Large futures.** `cli::run` needs more than a 2 MiB stack in debug builds; the e2e test runs it on a 64 MiB
   thread.

## Tests

`cargo test`: 47 tests, all passing. `cargo clippy --all-targets -- -D warnings`: clean. `cargo fmt --check`: clean
(`rustfmt.toml` sets `max_width = 120`).

- Unit (27): `frame` (7: parse, byte-identical reply, 501 quirk, auth echo, split, pipelined, garbage skip), `store` (8:
  shared baseline, overlay write/delete, key order, mistyped record, byte-width padding, user widths, short arrays and
  object-for-table, UTF-8 cut), `events` (4: boot order, burst counts, Id interleaving, ring limit and pruning),
  `clock` (3: civil conversion, local = UTC + offset, source write), `dynamic` (5: health mask, boot window,
  determinism, raw delta, modules).
- Integration through `Device::handle` with frames (`tests/api.rs`, 19): handshake identity; write→read roundtrip and
  per-instance isolation; whole-record PUT; TrafficPlan CRUD; DetectorGroup CRUD; 805/832; new user login and hidden
  password; 780/601/400 and the unvalidated conflict table; nine 501 cases with the quirk; wrong-password echo;
  `PUT /Network` drop and 613/611; cabinet 843/844; clock, timezone and local frame time; plan forcing running time;
  safe-mode events; flashing at 100 ms sampling; split and pipelined frames; event bursts; detectors and raw mask.
- End to end through the real simulator over TCP (`tests/e2e.rs`, 1): handshake with a derived fictitious serial,
  PUT/GET persistence, POST and DELETE answered immediately, a frame split across two TCP writes, `PUT /Network`
  dropping the session, and state plus events surviving into the next session.

## RAM and CPU

Release build, `--connect` to a local fake central, 45 s per run, `--log /dev/null`. RAM is the peak RSS (`VmHWM`);
CPU at start-up is the process CPU time in the first 5 s; steady CPU is the average from 5 s to the end (100% = one
core). Idle uses the brief's `measure2.sh` (the central accepts and never sends). Load uses a variant of it whose
central (`central.py`, scratchpad `estA/mem/`) does the handshake (`/Device`, `/GPS`, `/BaseController`), one PUT that
creates an overlay document, then polls `/RealTime/1` and `/SignalGroupsStates` every second and `/BaseController`,
`/Clock/State`, `/DetectorRaw/latest` and `/Events/LastEvent` every 5 s on every connection.

| Instances | Central | RAM peak | CPU first 5 s | CPU steady | Connections | Replies in 45 s |
|---|---|---|---|---|---|---|
| 100 | idle | 18 MiB | 0.18 s | 0.0% | 100 | — |
| 2000 | idle | 120 MiB | 3.12 s | 0.3% | 2000 | — |
| 100 | polling | 21 MiB | 0.46 s | 7.2% | 100 | 11 996 |
| 2000 | polling | 131 MiB | 5.94 s | 142.4% | 2000 | 218 743 (about 4 900/s) |

Under the same polling load, the previous replay build (`v0.4.0/bin`, built against an older Camazotz revision) peaked
at 1117 MiB with 147.2% steady CPU and 216 053 replies. The model therefore adds about 11 MiB over idle at 2000
instances under load, and CPU is dominated by the simulator's session handling rather than by the model. The idle runs
create no instance state at all: instances are created on their first request.

STATUS: DONE
