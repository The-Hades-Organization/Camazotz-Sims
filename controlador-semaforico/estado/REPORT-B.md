# Report B: measured signal engine

`SafeModeEngine` is gone. `MeasuredEngine` runs the engine measured in BEHAVIOR.md §2–§4 behind the unit A seam:
safe mode, boot and startup, stage intervals, `RealTime` counters, coordination with correction, the periodic schedule,
rule A (forced and emergency entries), rule B (returns at the cycle end), manual hold with `MaxGreen`, emergency demand
episodes, the critical-config guard and the clock-source bookkeeping.

The engine is stateless in time. Each instance keeps its last event (plan, stage, stage start, main-interval end,
forcing, emergency) in a boxed `Core` of about 1 KB. The API advances that state at the start of every request
(`Engine::advance`, called from `api::dispatch`), stepping from event to event in time order up to the request time,
and then answers from it. No task or timer runs per instance. Plans, the schedule and the safety parameters are read
from the store on each request: the shared baseline unless the instance rewrote them.

## Module map

| File | Contents |
|---|---|
| `src/engine/mod.rs` | `Engine` trait (now with `advance`, `in_safe_mode`, `emergency_plan`, and `on_strategy` with the previous record), `used_groups`, `conflict_table_empty` |
| `src/engine/measured.rs` | `MeasuredEngine`, `EngineState`/`Core`/`Vc` (per-instance state), the event stepper (`run`, `next_step`, `apply`), cycle start and correction, stage entry, rule A switch, fast-forward over idle cycles, the read views |
| `src/engine/plan.rs` | compact `Plan`/`Stage`/`Interval` parsed from a stored plan (only `StageCount` stages and `IntervalCount` intervals; stored garbage ignored), `Schedule` (periodic events, Sunday = 0, next change) |
| `src/api.rs` | `advance` before every request; the 650 guard on `PUT /CriticalConfig/*`; `GET …/EmergencyPlan` through the engine; Strategy writes pass the previous record; 630/631 on clock-source writes |
| `src/clock.rs` | the main clock is the host clock and no write moves it; per-source `LastUpdateUTCEpoch`, `SourceOk` and `DeviationFromMain` bookkeeping (§3) |
| `src/events.rs` | codes 630 and 631 |
| `tests/engine.rs` | one acceptance test per §11 item (21 tests, items 1–13) and a fast-forward equivalence test |
| `tests/replay.rs` | the r4 replay (below) |

## §11 checklist

Every test drives `Device::handle` with frames and a fake clock, and samples `/RealTime/1`, `/SignalGroupsStates` and
`/VirtualControllers/1/State`. Tolerance ±0.2 s and ±2 ds, as §11 asks. All pass.

| Item | Test (`tests/engine.rs`) | Result |
|---|---|---|
| 1 Colour encoding, driven groups | `item01_given_plan_running_when_sampling_then_only_used_groups_are_driven_and_never_both_green` | pass |
| 2 Safe mode and flashing | `item02_given_green_when_safe_mode_is_forced_then_flashing_starts_without_clearance` | pass |
| 3 Boot and startup | `item03_given_safe_off_late_when_starting_then_flash_all_red_and_plan`, `item03_given_safe_off_right_after_boot_when_starting_then_boot_flashing_comes_first` (plan at PUT + 12.55 s; r4 12.62 s), `item03_given_empty_conflict_table_when_leaving_safe_mode_then_the_device_refuses` | pass |
| 4 Interval progression | `item04_given_plan_one_free_running_when_sampling_then_intervals_follow_the_measured_table`, `item04_given_plan_two_when_stage_three_wraps_then_group_one_keeps_green_without_clearance` | pass |
| 5 RealTime counters | `item05_given_plan_one_cycle_when_reading_real_time_then_counters_match` | pass |
| 6 Coordination and correction | `item06_given_plan_one_started_29_s_late_…` (−50, `[220,170]`), `item06_given_plan_two_started_at_18_…` (+180, `[90,90,150]`), `item06_given_plan_one_started_at_9_…` (+90, `[90,160]`) | pass |
| 7 Schedule | `item07_given_friday_morning_when_selecting_then_plan_one_and_a_new_weekday_takes_over_at_cycle_end` | pass |
| 8 Rule A | `item08_given_forcing_early_in_stage_one_…`, `item08_given_forcing_late_in_stage_two_…` | pass |
| 9 Rule B | `item09_given_unforce_in_stage_three_when_cycle_ends_then_schedule_plan_returns`, `item09_given_forcing_duration_when_it_expires_then_775_and_plan_one_at_the_cycle_end` | pass |
| 10 Manual hold | `item10_given_manual_hold_when_holding_and_releasing_then_green_is_kept_and_cleared_at_once`, `item10_given_hold_of_200_s_when_green_reaches_max_green_then_yellow_comes_at_180_s` | pass |
| 11 Emergency episodes | `item11_given_emergency_when_demand_episodes_run_then_rule_a_enters_and_rule_b_returns` | pass |
| 12 Critical-config guard | `item12_given_engine_running_when_probing_config_paths_then_critical_ones_refuse_with_650` (8 × 650, 6 × 200, `CycleCounter` unchanged) | pass |
| 13 Commands with no effect | `item13_given_commands_without_effect_when_sent_then_colours_match_a_run_without_them` (0 mismatches over 120 s against a twin instance) | pass |
| — Lazy advance | `given_instance_left_alone_for_hours_when_read_then_state_matches_one_polled_all_along` (12 h idle across the 22:00 schedule change equals 5 s polling) | pass |

Checks: `cargo test` 72 tests (29 unit, 19 API, 1 e2e, 22 engine, 1 replay), all passing; `cargo clippy --all-targets
-- -D warnings` clean; `cargo fmt --check` clean. Heavy commands ran through the gate queue.

## r4 replay

`tests/replay.rs` reads `runs/r4/behavior.jsonl` (path from `CONTROLLER_REPLAY_JSONL`, or the local copy beside the
repository; it skips when absent, so the recording stays out of git). Every write of the run goes into the model at its
time, and every `/SignalGroupsStates` and `/RealTime/1` read is compared with the recorded answer. Colours (G1/G2) are
compared only in `Mode 6`: the flash phase is free-running and unrelated to the clock (§2.5).

Two fitted constants: the device clock runs 0.1 s behind the host (bounded to 0.06–0.16 s by `UTCTimestamp` at cycle
starts), and the boot fraction (…0823.45) that puts the first plan start inside the observed window. Nothing else is
fitted. A mismatch counts as *boundary* when the model gives the recorded colour 0.25 s earlier or later (two probe
instances), and *sync-second* when model and device sit in the same cycle with `OffsetError` 10 apart (the cycle start
landed on the other side of a whole second).

| Phase | Mode 6 colour samples | Boundary | Sync-second | Away from boundaries |
|---|---|---|---|---|
| free1 (free-running window) | 532 | 12 | 0 | **0** |
| forced2 | 594 | 6 | 0 | **0** |
| unforced | 346 | 5 | 0 | **0** |
| adv4-0…3 (manual hold, AdvanceStage) | 186 | 0 | 0 | **0** |
| free2 | 198 | 3 | 0 | **0** |
| setpoint-timeout | 198 | 8 | 0 | **0** |
| sp-off | 198 | 6 | 0 | **0** |
| setpoint | 396 | 8 | 0 | 153 (known: the unexplained stage stretch) |
| emergency, emergency-off | 594 | — | — | 261 mismatches in total (known: demand source) |
| clock-src1, clock-state, clock-back | 224 | — | — | 13 mismatches in total (phase inherited from the emergency window) |

Away from boundaries the model has **0 colour mismatches in 2252 samples** in every window it is meant to reproduce,
the free-running window included. The `RealTime` key (plan, `CycleCounter`, `OffsetError`, `Coordinated`) matches as
well there, except one sample: `Coordinated` turns true 0.04 s after a manual-off PUT in the model and one sample later
on the device (r4#5625).

The emergency and clock rows are not split into boundary and real: the probe instances have other seeds, so they draw
other demand episodes, and the classification is meaningless there. The replay asserts 0 away-from-boundary mismatches
outside the setpoint, emergency and clock windows.

Fitting the replay settled one rule that BEHAVIOR.md states differently: after a rule A cut, the entered stage runs
**Duration − cut + 1** ds (r4: cuts 41, 95, 40 → 130, 76, 131 ds in `LastCycle`), not Duration − cut. The extra tick is
what moves the cycle phase from …0.9 to …0.0 at the first forced entry; without it the plan-2 corrective cycle starts in
the wrong second and the next 2 minutes drift by 0.85 s.

## Deviations

1. **Forcing registration (774) 1.0 s after the PUT.** The device takes 1.6–3.5 s; §11 item 8 asks for the switch
   within 1 s when the green is already past 4 s. 774 is stamped at the registration, expiry counts from it.
2. **Rule A remaining time** is Duration − cut + 1 (above), from the r4 `LastCycle` values; §4 and §11 say Duration −
   elapsed. The cut itself happens at exactly 40 ds of green (r4 saw 40 and 41).
3. **Emergency demand** comes from a seeded generator on a 5 s grid starting at the first second after the enable PUT:
   first episode 10 s, then 5 or 10 s on and 5 to 25 s off, per instance and per enable. The device follows an
   unknown source (§10 gap 4). Rule A fires at the 894 instant; r4 switched about 0.9 s later. `Demanded` reads true
   while an episode is on and false after disable (the device kept it true after disable).
4. **Mode 4** ends at boot + 5.5 s (r3 5.2 s, r4 5.9 s). Startup all red starts exactly `BlinkingYellowTime` after
   `Mode 5`, not at the next flash phase.
5. **No correction under manual hold** at a cycle start: `OffsetError 0` (r3#14142 restarted off-sync under hold with
   0). Coordination disabled in the strategy or the plan also means no correction and `Coordinated false`
   (unobserved).
6. **MaxGreen ends any held stage**, including the last stage of a cycle, so a hold longer than 180 s on the last stage
   wraps and lets rule B run. r3 never held the last stage that long.
7. **Entry with different greens** (never observed, §10 gap 5): the new plan starts at stage 1 at the end of the current
   stage, as a cycle start with the item 6 correction.
8. **No valid plan** (missing, or `StageCount` 0) after startup or at a wrap: the VC flashes in `Mode 2`.
9. **630/631** are logged when the sent `CurrentUTCEpoch` differs from the main clock, not only on the first set. Both
   readings fit r3 and r4 (the set logged, the restore did not).
10. **650 guard** covers the whole `/CriticalConfig/` prefix, so `DetectorImportanceConfig` answers 650 instead of 400
    while running (not probed, §1).
11. **A forcing PUT that changes the plan** logs 776 with the new plan and re-registers (774); a same-plan re-PUT
    restarts `ForcedPlanRunningTime` (unobserved).
12. **Forcing registration and emergency episodes** advance only out of safe mode; a forcing written in safe mode
    registers when safe mode ends.
13. **AdvanceStage and setpoints** are accepted with no effect, as §11 says (§10 gaps 1–2); the one stretched stage of
    r4 is not reproduced. `ExchangingPlan` is always false.
14. **Unit A's clock-source write moved the main clock**; it no longer does (§3). The unit A test was updated.

## RAM and CPU

Release build, same method as unit A (`measure2.sh`, `measure_load.sh`; copies in scratchpad `estB/mem/`): `--connect`
to a local fake central, 45 s per run, `--log /dev/null`. RAM is the peak RSS; CPU first 5 s is process CPU time;
steady CPU is the average from 5 s to the end (100% = one core). The polling central does the handshake, one PUT, then
`/RealTime/1` and `/SignalGroupsStates` every second and four more paths every 5 s. "Engine running" is the same
central plus three PUTs after the handshake (conflict table, manual control off, safe mode off), so every instance runs
plan 1 with coordination; unit A had no such case.

| Instances | Central | Unit A RAM peak | Unit B RAM peak | Unit A CPU first 5 s | Unit B CPU first 5 s | Unit A CPU steady | Unit B CPU steady | Unit A replies | Unit B replies |
|---|---|---|---|---|---|---|---|---|---|
| 100 | idle | 18 MiB | 17 MiB | 0.18 s | 0.18 s | 0.0% | 0.0% | — | — |
| 2000 | idle | 120 MiB | 120 MiB | 3.12 s | 3.25 s | 0.3% | 0.3% | — | — |
| 100 | polling (safe mode) | 21 MiB | 21 MiB | 0.46 s | 0.46 s | 7.2% | 7.6% | 11 996 | 11 998 |
| 2000 | polling (safe mode) | 131 MiB | 133 MiB | 5.94 s | 6.13 s | 142.4% | 146.3% | 218 743 | 218 154 |
| 100 | polling, engine running | — | 22 MiB | — | 0.61 s | — | 7.5% | — | 12 298 |
| 2000 | polling, engine running | — | 155 MiB | — | 9.43 s | — | 149.2% | — | 222 526 |

Reading the table:

- Idle and safe-mode polling are unchanged within run-to-run noise: +2 MiB and +4 points of one core at 2000
  instances. In safe mode `advance` returns after one comparison; the boxed engine state (about 1 KB) is created on the
  first request.
- With every instance running a plan, 2000 instances peak 22 MiB above safe-mode polling. Each instance then also holds
  three overlay documents (conflict table, strategy, base controller) written by the central, plus its engine state.
  Steady CPU rises by 3 points of one core (149.2% vs 146.3%) for about 4 900 replies per second, so the engine's
  per-request cost (store lookups, one plan parse, the event stepper) stays small next to the simulator's session
  handling. The first-5 s CPU grows (9.4 s vs 6.1 s) because the three extra PUTs per connection land in the start-up
  window.

## Candidate Camazotz changes

1. **Replay comparator.** `tests/replay.rs` is generic in shape: feed a recorded HTTP-level session into a stateful
   simulator at the recorded times and compare chosen fields per path, with a jitter window and probe instances. A
   `camazotz replay --compare` (or a library helper) would give every stateful simulator a fidelity number from its
   recordings.
2. **Timed-state-machine inference.** `r4fit.py` and this engine are the same model: a periodic sequence of intervals
   with per-group outputs, a cycle counter, and a sync rule. A detector that fits interval durations and per-state
   outputs from polled series (one sample per 200 ms here) would infer most of §2 automatically.
3. **Lazy engine helper in `camazotz-sim`.** The `next_step`/`apply` stepper that advances per-instance state to the
   request time, with a fast-forward over steady periods, is reusable by any simulator whose device has internal timers.
4. **Clock injection in hooks.** The hooks read `SystemTime::now()`; a clock on `Call` (or a simulator-wide clock
   option) would let the e2e tests and scenario runs use a fake clock end to end, as the engine tests do through
   `Device::handle`.
5. **Unit A's open items still stand:** close-after-reply, framing for unknown request types, instance identity on
   `Call`, and per-instance session open.

STATUS: DONE
