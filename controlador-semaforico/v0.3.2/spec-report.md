# Protocol report: `unnamed`

## Overview

| | |
|---|---|
| Transport | TCP |
| Port | unknown |
| Framing | 5-digit ASCII decimal length as the first digit token after separator 0x00, 23 trailing byte(s) not counted |
| Device role | client (the device dials out) |
| Message types | 4 (2 requests, 2 responses) |

## Expected fidelity

No response carries a fidelity record yet, so no level is claimed.

## Conversation states

2 states and 4 transitions from 1 session(s), k = 2, confidence 0.21. The initial state is `s0`.

- a single session: the automaton generalises only from the repetition inside it

```mermaid
flowchart LR
    start(( )) --> n_s0
    n_s0(("s0 (loop) (end x1)"))
    n_s1(["s1 (loop)"])
    n_s0 -->|"→ to_device.key_000 x177 [loop]"| n_s0
    n_s0 -->|"← from_device.key_000 x177 [loop]"| n_s0
    n_s0 -->|"→ to_device.key_002 x5 [loop]"| n_s1
    n_s1 -->|"← from_device.key_002 x5 [loop]"| n_s0
```

## Message type `to_device.key_000`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_000`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `01` | 0.90 |
| `field_01` | 1 | 6 | big-endian | volatile | 0.80 |
| `field_02` | 7 | 22 | big-endian | volatile | 0.80 |
| `field_03` | 29 | 1 | big-endian | constant `00` | 0.90 |
| `field_04` | 30 | 15 | big-endian | volatile | 0.80 |
| `field_05` | 45 | 1 | big-endian | constant `00` | 0.90 |
| `field_06` | 46 | 3 | big-endian | constant `303030` | 0.80 |
| `field_07` | 49 | 1 | big-endian | constant `00` | 0.90 |
| `field_08` | 50 | 41 | big-endian | string (ascii) | 0.80 |
| `field_09` | 91 | 1 | big-endian | constant `00` | 0.90 |
| `field_10` | 92 | 1 | big-endian | variants {``, `30`} | 0.80 |
| `field_11` | 93 | 1 | big-endian | constant `00` | 0.90 |
| `field_12` | 94 | 1 | big-endian | variants {``, `30`} | 0.80 |
| `field_13` | 95 | 1 | big-endian | constant `00` | 0.90 |
| `field_14` | 96 | 5 | big-endian | constant `3030303030` | 0.80 |
| `field_15` | 101 | 1 | big-endian | constant `00` | 0.90 |
| `field_16` | 102 | 1 | big-endian | constant `00` | 0.90 |
| `field_17` | 103 | 10 | big-endian | timestamp | 0.80 |
| `field_18` | 113 | 1 | big-endian | constant `00` | 0.90 |
| `field_19` | 114 | 8 | big-endian | timestamp | 0.80 |
| `field_20` | 122 | 1 | big-endian | constant `00` | 0.90 |
| `field_21` | 123 | 1 | big-endian | constant `04` | 0.90 |

### Selectors

| Source | Echoed | Distinct values | Coverage | Confidence |
|---|---|---|---|---|
| field field_08 | yes | 41 | 0.87 | 0.98 |

Examples from the evidence:

```text
#0: 01 30 31 30 36 30 31 3a 3a 66 66 66 66 3a 31 32 37 2e 30 2e 30 2e 31 3a 32 31 30 37 39 00 31 32 37 2e 30 2e 30 2e 31 3a 33 35 30 36 34 00 30 30 ... (88 bytes)
#23: 01 30 31 30 36 30 6f 3a 3a 66 66 66 66 3a 31 32 37 2e 30 2e 30 2e 31 3a 32 31 30 37 39 00 31 32 37 2e 30 2e 30 2e 31 3a 33 35 30 36 34 00 30 30 ... (94 bytes)
#46: 01 30 31 30 36 30 4c 3a 3a 66 66 66 66 3a 31 32 37 2e 30 2e 30 2e 31 3a 32 31 30 37 39 00 31 32 37 2e 30 2e 30 2e 31 3a 33 35 30 36 34 00 30 30 ... (102 bytes)
```

## Message type `to_device.key_002`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_002`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `01` | 0.62 |
| `field_01` | 1 | 6 | big-endian | volatile | 0.55 |
| `field_02` | 7 | 22 | big-endian | volatile | 0.55 |
| `field_03` | 29 | 1 | big-endian | constant `00` | 0.62 |
| `field_04` | 30 | 15 | big-endian | volatile | 0.55 |
| `field_05` | 45 | 1 | big-endian | constant `00` | 0.62 |
| `field_06` | 46 | 3 | big-endian | constant `303032` | 0.55 |
| `field_07` | 49 | 1 | big-endian | constant `00` | 0.62 |
| `field_08` | 50 | 34 | big-endian | string (ascii) | 0.55 |
| `field_09` | 84 | 1 | big-endian | constant `00` | 0.62 |
| `field_10` | 85 | 1 | big-endian | constant `30` | 0.55 |
| `field_11` | 86 | 1 | big-endian | constant `00` | 0.62 |
| `field_12` | 87 | 1 | big-endian | constant `30` | 0.55 |
| `field_13` | 88 | 1 | big-endian | constant `00` | 0.62 |
| `field_14` | 89 | 5 | big-endian | size | 0.55 |
| `field_15` | 94 | 1 | big-endian | constant `00` | 0.62 |
| `field_16` | 95 | 4215 | big-endian | string (ascii) | 0.55 |
| `field_17` | 4310 | 1 | big-endian | constant `00` | 0.62 |
| `field_18` | 4311 | 10 | big-endian | timestamp | 0.55 |
| `field_19` | 4321 | 1 | big-endian | constant `00` | 0.62 |
| `field_20` | 4322 | 8 | big-endian | timestamp | 0.55 |
| `field_21` | 4330 | 1 | big-endian | constant `00` | 0.62 |
| `field_22` | 4331 | 1 | big-endian | constant `04` | 0.62 |

### JSON body in field `field_16`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | mixed | yes | length 2 to 8 | unknown | 0.00 |
| `$[]` | mixed | no | length 8 to 8 | unknown | 0.00 |
| `$[][]` | bool | no | - | constant `false` | 0.21 |
| `$[].Id` | integer | no | 1 to 8 | unknown | 0.21 |
| `$[].Description` | string | no | length 18 to 18 | unknown | 0.21 |
| `$[].Enable` | bool | no | - | enumeration {`true`, `false`} | 0.21 |
| `$[].VirtualControllerId` | integer | no | 0 to 1 | enumeration {`1`, `0`} | 0.21 |
| `$[].GroupType` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters` | object | no | length 10 to 10 | unknown | 0.00 |
| `$[].SafetyParameters.MinCleanRed` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters.MaxCleanRed` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters.MinPedestrianFlashingRed` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters.MaxPedestrianFlashingRed` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters.MinYellow` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters.MaxYellow` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters.SafetyGreen` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters.MaxGreen` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters.MinTransition` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].SafetyParameters.MaxCycle` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].CurrentValues` | object | no | length 4 to 4 | unknown | 0.00 |
| `$[].CurrentValues.Red` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].CurrentValues.Red.PartialFailure` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].CurrentValues.Red.TotalFailure` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].CurrentValues.Yellow` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].CurrentValues.Yellow.PartialFailure` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].CurrentValues.Yellow.TotalFailure` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].CurrentValues.Green` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].CurrentValues.Green.PartialFailure` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].CurrentValues.Green.TotalFailure` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].CurrentValues.PedestrianRed` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].CurrentValues.PedestrianRed.PartialFailure` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].CurrentValues.PedestrianRed.TotalFailure` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].IntermittentColor` | integer | no | 1 to 1 | constant `1` | 0.21 |
| `$.Id` | integer | no | 0 to 0 | unknown | 0.21 |
| `$.CurrentUTCEpoch` | integer | no | 1796120818 to 1796120818 | timestamp (epoch seconds) | 0.21 |
| `$.SourceOk` | bool | no | - | unknown | 0.21 |
| `$.State` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.State.Mode` | integer | no | 0 to 2 | unknown | 0.37 |
| `$.State.Health` | integer | no | 0 to 3 | unknown | 0.37 |
| `$.State.SafeModeSwitchActive` | bool | no | - | constant `false` | 0.37 |
| `$.State.InternalModeSwitchActive` | bool | no | - | constant `true` | 0.37 |
| `$.Config` | object | no | length 1 to 1 | unknown | 0.00 |
| `$.Config.ForceSafeMode` | bool | no | - | unknown | 0.37 |

Examples from the evidence:

```text
#133: 01 30 31 30 36 32 61 3a 3a 66 66 66 66 3a 31 32 37 2e 30 2e 30 2e 31 3a 32 31 30 37 39 00 31 32 37 2e 30 2e 30 2e 31 3a 33 35 30 36 34 00 30 30 ... (518 bytes)
#136: 01 30 31 30 36 32 64 3a 3a 66 66 66 66 3a 31 32 37 2e 30 2e 30 2e 31 3a 32 31 30 37 39 00 31 32 37 2e 30 2e 30 2e 31 3a 33 35 30 36 34 00 30 30 ... (4326 bytes)
#152: 01 30 31 30 36 32 74 3a 3a 66 66 66 66 3a 31 32 37 2e 30 2e 30 2e 31 3a 32 31 30 37 39 00 31 32 37 2e 30 2e 30 2e 31 3a 33 35 30 36 34 00 30 30 ... (158 bytes)
```

## Message type `from_device.key_000`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: `to_device.key_000`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `01` | 0.90 |
| `field_01` | 1 | 6 | big-endian | echo | 0.80 |
| `field_02` | 7 | 10 | big-endian | masked (serial) | 0.80 |
| `field_03` | 17 | 1 | big-endian | constant `00` | 0.90 |
| `field_04` | 18 | 22 | big-endian | echo | 0.80 |
| `field_05` | 40 | 1 | big-endian | constant `00` | 0.90 |
| `field_06` | 41 | 3 | big-endian | constant `303030` | 0.80 |
| `field_07` | 44 | 1 | big-endian | constant `00` | 0.90 |
| `field_08` | 45 | 41 | big-endian | echo | 0.80 |
| `field_09` | 86 | 1 | big-endian | constant `00` | 0.90 |
| `field_10` | 87 | 1 | big-endian | variants {``, `30`} | 0.80 |
| `field_11` | 88 | 1 | big-endian | constant `00` | 0.90 |
| `field_12` | 89 | 1 | big-endian | variants {``, `30`} | 0.80 |
| `field_13` | 90 | 1 | big-endian | constant `00` | 0.90 |
| `field_14` | 91 | 5 | big-endian | size | 0.80 |
| `field_15` | 96 | 1 | big-endian | constant `00` | 0.90 |
| `field_16` | 97 | 20056 | big-endian | string (utf8) | 0.80 |
| `field_17` | 20153 | 1 | big-endian | constant `00` | 0.90 |
| `field_18` | 20154 | 12 | big-endian | string (ascii) | 0.80 |
| `field_19` | 20166 | 1 | big-endian | constant `00` | 0.90 |
| `field_20` | 20167 | 8 | big-endian | timestamp | 0.80 |
| `field_21` | 20175 | 1 | big-endian | constant `00` | 0.90 |
| `field_22` | 20176 | 1 | big-endian | constant `04` | 0.90 |

### JSON body in field `field_16`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | mixed | yes | length 0 to 99 | unknown | 0.00 |
| `$.Serial` | string | no | length 10 to 10 | unknown | 0.21 |
| `$.MacString` | string | no | length 17 to 17 | unknown | 0.21 |
| `$.Model` | string | no | length 20 to 20 | unknown | 0.21 |
| `$.HardwareVersion` | string | no | length 10 to 10 | unknown | 0.21 |
| `$.FirmwareVersion` | string | no | length 10 to 10 | unknown | 0.21 |
| `$.DevelopVersion` | string | no | length 5 to 5 | unknown | 0.21 |
| `$.Description` | string | no | length 40 to 40 | unknown | 0.21 |
| `$.UseFrontSD` | bool | no | - | unknown | 0.21 |
| `$.Latitude` | integer | no | -10000000 to -10000000 | constant `-10000000` | 0.37 |
| `$.Longitude` | integer | no | -30000000 to -30000000 | constant `-30000000` | 0.37 |
| `$.LastUpdateEpoch` | integer | no | 0 to 0 | constant `0` | 0.37 |
| `$.State` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.State.Mode` | integer | no | 0 to 2 | enumeration {`0`, `2`} | 0.88 |
| `$.State.Health` | integer | no | 0 to 3 | enumeration {`0`, `3`} | 0.88 |
| `$.State.SafeModeSwitchActive` | bool | no | - | constant `false` | 0.88 |
| `$.State.InternalModeSwitchActive` | bool | no | - | constant `true` | 0.88 |
| `$.Config` | object | no | length 1 to 3 | unknown | 0.00 |
| `$.Config.ForceSafeMode` | bool | no | - | enumeration {`true`, `false`} | 0.88 |
| `$.CurrentPlanId` | integer | no | 0 to 0 | constant `0` | 1.00 |
| `$.ExchangingPlan` | bool | no | - | constant `false` | 1.00 |
| `$.LastCycle` | array | no | length 16 to 16 | unknown | 0.00 |
| `$.LastCycle[]` | integer | no | 0 to 0 | constant `0` | 1.00 |
| `$.StageTimes` | array | no | length 16 to 16 | unknown | 0.00 |
| `$.StageTimes[]` | integer | no | 0 to 0 | constant `0` | 1.00 |
| `$.Coordinated` | bool | no | - | constant `false` | 1.00 |
| `$.CycleTime` | integer | no | 0 to 0 | constant `0` | 1.00 |
| `$.Offset` | integer | no | 0 to 0 | constant `0` | 1.00 |
| `$.CycleCounter` | integer | no | 0 to 0 | constant `0` | 1.00 |
| `$.UTCTimestamp` | integer | no | 1796120778 to 1796120828 | timestamp (epoch seconds) | 1.00 |
| `$.OffsetError` | integer | no | 0 to 0 | constant `0` | 1.00 |
| `$[]` | mixed | no | 0 to 0 | constant `0` | 1.00 |
| `$[].Id` | integer | no | 0 to 320 | unknown | 1.00 |
| `$[].DesiredState` | array | no | length 4 to 4 | unknown | 0.00 |
| `$[].DesiredState[]` | bool | no | - | constant `false` | 1.00 |
| `$[].CurrentState` | array | no | length 4 to 4 | unknown | 0.00 |
| `$[].CurrentState[]` | bool | no | - | enumeration {`false`, `true`} | 1.00 |
| `$[].AnalogRead` | array | no | length 4 to 4 | unknown | 0.00 |
| `$[].AnalogRead[]` | integer | no | 0 to 0 | constant `0` | 1.00 |
| `$[].IsConnected` | bool | no | - | enumeration {`false`, `true`} | 1.00 |
| `$[].AnalogSignalHeadType` | integer | no | 0 to 0 | constant `0` | 1.00 |
| `$.latest` | string | no | length 501 to 788 | unknown | 0.90 |
| `$.LastEvent` | integer | no | 320 to 320 | unknown | 0.21 |
| `$[].TimestampUTC` | integer | no | 1796060496 to 1796120783 | timestamp (epoch seconds) | 0.50 |
| `$[].Code` | integer | no | 100 to 903 | unknown | 0.50 |
| `$[].Message` | string | no | length 20 to 48 | unknown | 0.50 |
| `$.Config.InternalLights` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$.Config.Ventilation` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$.Config.VentilationThreshold` | integer | no | 60 to 60 | constant `60` | 0.50 |
| `$.State.DoorIsOpen` | bool | no | - | constant `false` | 0.50 |
| `$.State.InternalLightsOn` | bool | no | - | constant `false` | 0.50 |
| `$.State.TemperatureSensor` | object | no | length 2 to 2 | unknown | 0.00 |
| `$.State.TemperatureSensor.Connected` | bool | no | - | constant `false` | 0.50 |
| `$.State.TemperatureSensor.Value` | integer | no | -300 to -300 | constant `-300` | 0.50 |
| `$.State.VentilationOn` | bool | no | - | constant `false` | 0.50 |
| `$.TimezoneOffset` | integer | no | -180 to -180 | unknown | 0.21 |
| `$.DST` | object | no | length 2 to 2 | unknown | 0.00 |
| `$.DST.ManualSeasonAdjust` | integer | no | 0 to 0 | unknown | 0.21 |
| `$.DST.AutoAdjust` | object | no | length 3 to 3 | unknown | 0.00 |
| `$.DST.AutoAdjust.Enable` | bool | no | - | unknown | 0.21 |
| `$.DST.AutoAdjust.Rule` | integer | no | 5500 to 5500 | unknown | 0.21 |
| `$.DST.AutoAdjust.CurrentDSTAdjustment` | integer | no | 0 to 0 | unknown | 0.21 |
| `$.SourcePriorityOrder` | array | no | length 5 to 5 | unknown | 0.00 |
| `$.SourcePriorityOrder[]` | integer | no | 0 to 4 | unknown | 0.21 |
| `$.SourceTimeouts` | array | no | length 4 to 4 | unknown | 0.00 |
| `$.SourceTimeouts[]` | object | no | length 2 to 2 | unknown | 0.00 |
| `$.SourceTimeouts[].Id` | integer | no | 1 to 4 | unknown | 0.21 |
| `$.SourceTimeouts[].Timeout` | integer | no | 86400 to 2592000 | unknown | 0.21 |
| `$.CurrentState` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.CurrentState.UTCEpoch` | integer | no | 1796120816 to 1796120818 | timestamp (epoch seconds) | 0.50 |
| `$.CurrentState.LocalEpoch` | integer | no | 1796110016 to 1796110018 | timestamp (epoch seconds), -10800 s from `$.CurrentState.UTCEpoch` | 0.50 |
| `$.CurrentState.ClockSourceId` | integer | no | 1 to 1 | constant `1` | 0.50 |
| `$.CurrentState.SourceOk` | bool | no | - | constant `false` | 0.50 |
| `$.Sources` | array | no | length 4 to 4 | unknown | 0.00 |
| `$.Sources[]` | object | no | length 5 to 5 | unknown | 0.00 |
| `$.Sources[].Id` | integer | no | 1 to 4 | enumeration {`1`, `2`, `3`, `4`} | 0.50 |
| `$.Sources[].LastUpdateUTCEpoch` | integer | no | 978307200 to 1792981264 | enumeration {`1792981264`, `978307200`} | 0.50 |
| `$.Sources[].DeviationFromMain` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$.Sources[].CurrentUTCEpoch` | integer | no | 1796120816 to 1796120818 | timestamp (epoch seconds) | 0.50 |
| `$.Sources[].SourceOk` | bool | no | - | constant `false` | 0.50 |
| `$[][]` | bool | no | - | constant `false` | 0.37 |
| `$.SignalGroups` | array | no | length 8 to 8 | unknown | 0.00 |
| `$.SignalGroups[]` | object | no | length 2 to 2 | unknown | 0.00 |
| `$.SignalGroups[].SignalHeads` | array | no | length 4 to 4 | unknown | 0.00 |
| `$.SignalGroups[].SignalHeads[]` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.SignalGroups[].SignalHeads[].UndesiredOn` | bool | no | - | constant `false` | 0.37 |
| `$.SignalGroups[].SignalHeads[].UndesiredOff` | bool | no | - | constant `false` | 0.37 |
| `$.SignalGroups[].SignalHeads[].LowCurrent` | bool | no | - | constant `false` | 0.37 |
| `$.SignalGroups[].SignalHeads[].NoCurrent` | bool | no | - | constant `false` | 0.37 |
| `$.SignalGroups[].NotConnected` | bool | no | - | constant `false` | 0.37 |
| `$.BlinkerFailure` | bool | no | - | constant `false` | 0.37 |
| `$.VirtualControllers` | array | no | length 4 to 4 | unknown | 0.00 |
| `$.VirtualControllers[]` | object | no | length 2 to 2 | unknown | 0.00 |
| `$.VirtualControllers[].MissingPlan` | bool | no | - | constant `false` | 0.37 |
| `$.VirtualControllers[].UnsafePlan` | bool | no | - | constant `false` | 0.37 |
| `$.RetainFault` | mixed | no | length 2 to 2 | constant `false` | 0.50 |
| `$.RetainFault.Status` | bool | no | - | constant `false` | 0.37 |
| `$.RetainFault.Clean` | bool | no | - | constant `false` | 0.37 |
| `$[].Description` | string | no | length 1 to 40 | unknown | 0.75 |
| `$[].Username` | string | no | length 12 to 12 | unknown | 0.21 |
| `$[].Permission` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.User` | object | no | length 5 to 5 | unknown | 0.00 |
| `$.User.Max` | integer | no | 11 to 11 | constant `11` | 0.37 |
| `$.User.CharName` | integer | no | 12 to 12 | constant `12` | 0.37 |
| `$.User.CharPassword` | integer | no | 12 to 12 | constant `12` | 0.37 |
| `$.User.CharDescription` | integer | no | 20 to 20 | constant `20` | 0.37 |
| `$.User.CharPermission` | integer | no | 15 to 15 | constant `15` | 0.37 |
| `$.Detectors` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.Detectors.Max` | integer | no | 48 to 48 | constant `48` | 0.37 |
| `$.Detectors.PerSlot` | integer | no | 8 to 8 | constant `8` | 0.37 |
| `$.Detectors.InductiveloopPerSlot` | integer | no | 4 to 4 | constant `4` | 0.37 |
| `$.Detectors.UpdateFreq` | integer | no | 10 to 10 | constant `10` | 0.37 |
| `$.DetectorData` | object | no | length 3 to 3 | unknown | 0.00 |
| `$.DetectorData.AggregateSnapshot` | object | no | length 3 to 3 | unknown | 0.00 |
| `$.DetectorData.AggregateSnapshot.Max` | integer | no | 12 to 12 | constant `12` | 0.37 |
| `$.DetectorData.AggregateSnapshot.Period` | integer | no | 5 to 5 | constant `5` | 0.37 |
| `$.DetectorData.AggregateSnapshot.Samples` | integer | no | 50 to 50 | constant `50` | 0.37 |
| `$.DetectorData.RawSnapshot` | object | no | length 2 to 2 | unknown | 0.00 |
| `$.DetectorData.RawSnapshot.Max` | integer | no | 400 to 400 | constant `400` | 0.37 |
| `$.DetectorData.RawSnapshot.StorageTime` | integer | no | 40 to 40 | constant `40` | 0.37 |
| `$.DetectorData.HealthSnapshot` | object | no | length 3 to 3 | unknown | 0.00 |
| `$.DetectorData.HealthSnapshot.Max` | integer | no | 8 to 8 | constant `8` | 0.37 |
| `$.DetectorData.HealthSnapshot.Period` | integer | no | 5 to 5 | constant `5` | 0.37 |
| `$.DetectorData.HealthSnapshot.UpdatesBetweenSamples` | integer | no | 50 to 50 | constant `50` | 0.37 |
| `$.DetectorGroups` | object | no | length 3 to 3 | unknown | 0.00 |
| `$.DetectorGroups.Max` | integer | no | 99 to 99 | constant `99` | 0.37 |
| `$.DetectorGroups.Detectors` | integer | no | 8 to 8 | constant `8` | 0.37 |
| `$.DetectorGroups.CharDescription` | integer | no | 40 to 40 | constant `40` | 0.37 |
| `$.Scheduling` | object | no | length 3 to 3 | unknown | 0.00 |
| `$.Scheduling.TrafficEvent` | integer | no | 99 to 99 | constant `99` | 0.37 |
| `$.Scheduling.ScheduledEvent` | integer | no | 99 to 99 | constant `99` | 0.37 |
| `$.Scheduling.PeriodicEvent` | integer | no | 99 to 99 | constant `99` | 0.37 |
| `$.TrafficPlans` | object | no | length 5 to 5 | unknown | 0.00 |
| `$.TrafficPlans.Max` | integer | no | 99 to 99 | constant `99` | 0.37 |
| `$.TrafficPlans.CharDescription` | integer | no | 40 to 40 | constant `40` | 0.37 |
| `$.TrafficPlans.IntermittentPlanId` | integer | no | 0 to 0 | constant `0` | 0.37 |
| `$.TrafficPlans.PlanOffId` | integer | no | 100 to 100 | constant `100` | 0.37 |
| `$.TrafficPlans.Stage` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.TrafficPlans.Stage.Max` | integer | no | 16 to 16 | constant `16` | 0.37 |
| `$.TrafficPlans.Stage.Intervals` | integer | no | 8 to 8 | constant `8` | 0.37 |
| `$.TrafficPlans.Stage.Demand` | integer | no | 8 to 8 | constant `8` | 0.37 |
| `$.TrafficPlans.Stage.DetectorsPerExtension` | integer | no | 2 to 2 | constant `2` | 0.37 |
| `$.Controller` | object | no | length 6 to 6 | unknown | 0.00 |
| `$.Controller.VirtualControllers` | integer | no | 4 to 4 | constant `4` | 0.37 |
| `$.Controller.SignalGroup` | integer | no | 8 to 8 | constant `8` | 0.37 |
| `$.Controller.NeoBusPhysicalSlots` | integer | no | 4 to 4 | constant `4` | 0.37 |
| `$.Controller.NeoBusVirtualSlots` | integer | no | 2 to 2 | constant `2` | 0.37 |
| `$.Controller.NeoBusCanFreq` | integer | no | 100000 to 100000 | constant `100000` | 0.37 |
| `$.Controller.JsonBuffer` | integer | no | 35000 to 35000 | constant `35000` | 0.37 |
| `$[].S` | integer | no | 1 to 6 | enumeration {`1`, `2`, `3`, `4`, `5`, `6`} | 0.50 |
| `$[].C` | integer | no | 1 to 8 | enumeration {`1`, `2`, `3`, `4`, `5`, `6`, `7`, `8`} | 0.50 |
| `$[].CFG` | object | no | length 3 to 3 | unknown | 0.00 |
| `$[].CFG.T` | integer | no | 0 to 3 | enumeration {`2`, `0`, `1`, `3`} | 0.37 |
| `$[].CFG.OGC` | bool | no | - | constant `false` | 0.37 |
| `$[].CFG.TF` | object | no | length 6 to 6 | unknown | 0.00 |
| `$[].CFG.TF.NT` | integer | no | 864000 to 864000 | constant `864000` | 0.37 |
| `$[].CFG.TF.CT` | integer | no | 360000 to 360000 | constant `360000` | 0.37 |
| `$[].CFG.TF.IT` | integer | no | 3000 to 3000 | constant `3000` | 0.37 |
| `$[].CFG.TF.NR` | bool | no | - | constant `true` | 0.37 |
| `$[].CFG.TF.CR` | bool | no | - | constant `true` | 0.37 |
| `$[].CFG.TF.IE` | bool | no | - | constant `true` | 0.37 |
| `$[].F` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].F.E` | bool | no | - | constant `false` | 0.37 |
| `$[].F.FC` | integer | no | 0 to 0 | constant `0` | 0.37 |
| `$.MDE` | object | no | length 1 to 1 | unknown | 0.00 |
| `$.MDE.TF` | object | no | length 6 to 6 | unknown | 0.00 |
| `$.MDE.TF.NT` | integer | no | 864000 to 864000 | constant `864000` | 0.37 |
| `$.MDE.TF.CT` | integer | no | 360000 to 360000 | constant `360000` | 0.37 |
| `$.MDE.TF.IT` | integer | no | 3000 to 3000 | constant `3000` | 0.37 |
| `$.MDE.TF.NR` | bool | no | - | constant `true` | 0.37 |
| `$.MDE.TF.CR` | bool | no | - | constant `true` | 0.37 |
| `$.MDE.TF.IE` | bool | no | - | constant `true` | 0.37 |
| `$.MDV` | object | no | length 1 to 1 | unknown | 0.00 |
| `$.MDV.TF` | object | no | length 6 to 6 | unknown | 0.00 |
| `$.MDV.TF.NT` | integer | no | 864000 to 864000 | constant `864000` | 0.37 |
| `$.MDV.TF.CT` | integer | no | 360000 to 360000 | constant `360000` | 0.37 |
| `$.MDV.TF.IT` | integer | no | 3000 to 3000 | constant `3000` | 0.37 |
| `$.MDV.TF.NR` | bool | no | - | constant `true` | 0.37 |
| `$.MDV.TF.CR` | bool | no | - | constant `true` | 0.37 |
| `$.MDV.TF.IE` | bool | no | - | constant `true` | 0.37 |
| `$.VirtualLoop` | object | no | length 1 to 1 | unknown | 0.00 |
| `$.VirtualLoop.TF` | object | no | length 6 to 6 | unknown | 0.00 |
| `$.VirtualLoop.TF.NT` | integer | no | 864000 to 864000 | constant `864000` | 0.37 |
| `$.VirtualLoop.TF.CT` | integer | no | 360000 to 360000 | constant `360000` | 0.37 |
| `$.VirtualLoop.TF.IT` | integer | no | 3000 to 3000 | constant `3000` | 0.37 |
| `$.VirtualLoop.TF.NR` | bool | no | - | constant `true` | 0.37 |
| `$.VirtualLoop.TF.CR` | bool | no | - | constant `true` | 0.37 |
| `$.VirtualLoop.TF.IE` | bool | no | - | constant `true` | 0.37 |
| `$.RP` | integer | no | 10 to 10 | unknown | 0.21 |
| `$.S` | integer | no | 6 to 6 | unknown | 0.21 |
| `$.C` | integer | no | 8 to 8 | unknown | 0.21 |
| `$.TS` | array | no | length 12 to 12 | unknown | 0.00 |
| `$.TS[]` | object | no | length 3 to 3 | unknown | 0.00 |
| `$.TS[].Id` | integer | no | 0 to 1646 | unknown | 0.21 |
| `$.TS[].Ts` | integer | no | 0 to 1796120813 | unknown | 0.21 |
| `$.TS[].TD` | array | no | length 48 to 48 | unknown | 0.00 |
| `$.TS[].TD[]` | object | no | length 3 to 3 | unknown | 0.00 |
| `$.TS[].TD[].T` | integer | no | 0 to 3 | enumeration {`2`, `0`, `1`, `3`} | 0.21 |
| `$.TS[].TD[].VC` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$.TS[].TD[].OR` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].Detectors` | array | no | length 8 to 8 | unknown | 0.00 |
| `$[].Detectors[]` | object | no | length 3 to 3 | unknown | 0.00 |
| `$[].Detectors[].T` | integer | no | 0 to 3 | enumeration {`2`, `0`, `1`, `3`} | 0.21 |
| `$[].Detectors[].S` | integer | no | 0 to 4 | enumeration {`1`, `0`, `2`, `3`, `4`} | 0.21 |
| `$[].Detectors[].C` | integer | no | 0 to 4 | enumeration {`1`, `2`, `3`, `4`, `0`} | 0.21 |
| `$[].ST` | object | no | length 5 to 5 | unknown | 0.00 |
| `$[].ST.CS` | integer | no | 0 to 4 | enumeration {`4`, `0`} | 0.21 |
| `$[].ST.LS` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].ST.FS` | integer | no | 0 to 1 | enumeration {`1`, `0`} | 0.21 |
| `$[].ST.PT` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].ST.NT` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$.message` | string | no | length 16 to 16 | constant `"Não implementado"` | 0.50 |
| `$.statusCode` | integer | no | 501 to 501 | constant `501` | 0.50 |
| `$.EnableFaultIsolation` | bool | no | - | unknown | 0.21 |
| `$.FaultGroups` | array | no | length 4 to 4 | unknown | 0.00 |
| `$.FaultGroups[]` | integer | no | 1 to 4 | unknown | 0.21 |
| `$.Enable` | bool | no | - | constant `true` | 0.50 |
| `$.AttemptTimes` | array | no | length 5 to 5 | unknown | 0.00 |
| `$.AttemptTimes[]` | integer | no | 30 to 14400 | enumeration {`30`, `300`, `1800`, `3600`, `14400`} | 0.50 |
| `$.RepeatRecovery` | bool | no | - | constant `true` | 0.50 |
| `$.StorageOk` | bool | no | - | unknown | 0.21 |
| `$.LastRegisterUTCEpoch` | integer | no | 1796120778 to 1796120778 | timestamp (epoch seconds) | 0.21 |
| `$[].Type` | integer | no | 0 to 7 | enumeration {`1`, `7`, `3`, `0`} | 0.60 |
| `$[].Timeout` | integer | no | 50 to 50 | constant `50` | 0.60 |
| `$[].VirtualSlotConfig` | object | no | length 3 to 3 | unknown | 0.00 |
| `$[].VirtualSlotConfig.IP` | string | no | length 16 to 16 | constant `"0.0.0.0         "` | 0.60 |
| `$[].VirtualSlotConfig.Port` | integer | no | 0 to 0 | constant `0` | 0.60 |
| `$[].VirtualSlotConfig.Timeout` | integer | no | 50 to 50 | constant `50` | 0.60 |
| `$[].Connected` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].InputsState` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$.IPConfig` | object | no | length 2 to 2 | unknown | 0.00 |
| `$.IPConfig.DHCP` | bool | no | - | unknown | 0.21 |
| `$.IPConfig.Static` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.IPConfig.Static.Address` | string | no | length 16 to 16 | unknown | 0.21 |
| `$.IPConfig.Static.Mask` | string | no | length 16 to 16 | unknown | 0.21 |
| `$.IPConfig.Static.Gateway` | string | no | length 16 to 16 | unknown | 0.21 |
| `$.IPConfig.Static.DNS` | string | no | length 16 to 16 | unknown | 0.21 |
| `$.ClientConn` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.ClientConn.Hostname` | string | no | length 1 to 1 | unknown | 0.21 |
| `$.ClientConn.IP` | string | no | length 9 to 9 | unknown | 0.21 |
| `$.ClientConn.Port` | integer | no | 21379 to 21379 | unknown | 0.21 |
| `$.ClientConn.Timeout` | integer | no | 10 to 10 | unknown | 0.21 |
| `$.ListeningConn` | object | no | length 2 to 2 | unknown | 0.00 |
| `$.ListeningConn.Port` | integer | no | 0 to 0 | unknown | 0.21 |
| `$.ListeningConn.Timeout` | integer | no | 0 to 0 | unknown | 0.21 |
| `$.IPStatus` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.IPStatus.Address` | string | no | length 0 to 0 | unknown | 0.21 |
| `$.IPStatus.Mask` | string | no | length 0 to 0 | unknown | 0.21 |
| `$.IPStatus.Gateway` | string | no | length 0 to 0 | unknown | 0.21 |
| `$.IPStatus.DNS` | string | no | length 0 to 0 | unknown | 0.21 |
| `$[].CurrentPlanId` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].ExchangingPlan` | bool | no | - | constant `false` | 0.21 |
| `$[].LastCycle` | array | no | length 16 to 16 | unknown | 0.00 |
| `$[].LastCycle[]` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].StageTimes` | array | no | length 16 to 16 | unknown | 0.00 |
| `$[].StageTimes[]` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].Coordinated` | bool | no | - | constant `false` | 0.21 |
| `$[].CycleTime` | integer | no | 0 to 1000 | unknown | 0.37 |
| `$[].Offset` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].CycleCounter` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].UTCTimestamp` | integer | no | 1796120817 to 1796120817 | constant `1796120817` | 0.21 |
| `$[].OffsetError` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$.Status` | bool | no | - | unknown | 0.21 |
| `$.Clean` | bool | no | - | unknown | 0.21 |
| `$.SafetyGreen` | integer | no | 40 to 40 | constant `40` | 0.37 |
| `$.MinYellow` | integer | no | 30 to 30 | constant `30` | 0.37 |
| `$.MinPedestrianFlashingRed` | integer | no | 40 to 40 | constant `40` | 0.37 |
| `$.MinCleanRed` | integer | no | 10 to 10 | constant `10` | 0.37 |
| `$.MinTransition` | integer | no | 40 to 40 | constant `40` | 0.37 |
| `$.MaxGreen` | integer | no | 1800 to 1800 | constant `1800` | 0.37 |
| `$.MaxYellow` | integer | no | 50 to 50 | constant `50` | 0.37 |
| `$.MaxPedestrianFlashingRed` | integer | no | 300 to 300 | constant `300` | 0.37 |
| `$.MaxCleanRed` | integer | no | 100 to 100 | constant `100` | 0.37 |
| `$.MaxCycle` | integer | no | 1800 to 1800 | constant `1800` | 0.37 |
| `$[].Enable` | bool | no | - | enumeration {`true`, `false`} | 0.50 |
| `$[].VirtualControllerId` | integer | no | 0 to 1 | enumeration {`1`, `0`} | 0.50 |
| `$[].CurrentValues` | object | no | length 4 to 4 | unknown | 0.00 |
| `$[].CurrentValues.Red` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].CurrentValues.Red.TotalFailure` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].CurrentValues.Red.PartialFailure` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].CurrentValues.Yellow` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].CurrentValues.Yellow.TotalFailure` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].CurrentValues.Yellow.PartialFailure` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].CurrentValues.Green` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].CurrentValues.Green.TotalFailure` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].CurrentValues.Green.PartialFailure` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].CurrentValues.PedestrianRed` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].CurrentValues.PedestrianRed.TotalFailure` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].CurrentValues.PedestrianRed.PartialFailure` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].GroupType` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters` | object | no | length 10 to 10 | unknown | 0.00 |
| `$[].SafetyParameters.SafetyGreen` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters.MinYellow` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters.MinPedestrianFlashingRed` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters.MinCleanRed` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters.MinTransition` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters.MaxGreen` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters.MaxYellow` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters.MaxPedestrianFlashingRed` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters.MaxCleanRed` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$[].SafetyParameters.MaxCycle` | integer | no | 0 to 0 | constant `0` | 0.50 |
| `$.Red` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.Red.CannotTurnOff` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.Red.CannotTurnOn` | integer | no | 0 to 0 | unknown | 0.21 |
| `$.Red.LowCurrent` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.Red.NoCurrent` | integer | no | 0 to 0 | unknown | 0.21 |
| `$.Yellow` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.Yellow.CannotTurnOff` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.Yellow.CannotTurnOn` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.Yellow.LowCurrent` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.Yellow.NoCurrent` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.Green` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.Green.CannotTurnOff` | integer | no | 0 to 0 | unknown | 0.21 |
| `$.Green.CannotTurnOn` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.Green.LowCurrent` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.Green.NoCurrent` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.PedestrianRed` | object | no | length 4 to 4 | unknown | 0.00 |
| `$.PedestrianRed.CannotTurnOff` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.PedestrianRed.CannotTurnOn` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.PedestrianRed.LowCurrent` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.PedestrianRed.NoCurrent` | integer | no | 1 to 1 | unknown | 0.21 |
| `$.BlinkingYellowTime` | integer | no | 40 to 40 | unknown | 0.21 |
| `$.AllRedTime` | integer | no | 50 to 50 | unknown | 0.21 |
| `$[].Config` | object | no | length 2 to 2 | unknown | 0.00 |
| `$[].Config.Enable` | bool | no | - | unknown | 0.21 |
| `$[].Config.Description` | string | no | length 40 to 40 | unknown | 0.21 |
| `$[].State` | object | no | length 3 to 3 | unknown | 0.00 |
| `$[].State.Mode` | integer | no | 1 to 2 | unknown | 0.21 |
| `$[].State.CurrentPlanId` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].State.UsedGroups` | array | no | length 8 to 8 | unknown | 0.00 |
| `$[].State.UsedGroups[]` | bool | no | - | enumeration {`true`, `false`} | 0.21 |
| `$[].Strategy` | object | no | length 7 to 7 | unknown | 0.00 |
| `$[].Strategy.EnableCoordination` | bool | no | - | constant `true` | 0.21 |
| `$[].Strategy.CoordinationType` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].Strategy.EnableActuation` | bool | no | - | constant `true` | 0.21 |
| `$[].Strategy.EnableAdvancedAdaptative` | bool | no | - | constant `false` | 0.21 |
| `$[].Strategy.PlanSelection` | object | no | length 6 to 6 | unknown | 0.00 |
| `$[].Strategy.PlanSelection.EnablePeriodicEvent` | bool | no | - | constant `true` | 0.21 |
| `$[].Strategy.PlanSelection.EnableScheduledEvent` | bool | no | - | constant `true` | 0.21 |
| `$[].Strategy.PlanSelection.EnableTrafficEvent` | bool | no | - | constant `false` | 0.21 |
| `$[].Strategy.PlanSelection.EnableManualPlan` | bool | no | - | constant `false` | 0.21 |
| `$[].Strategy.PlanSelection.DefaultPlanId` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].Strategy.PlanSelection.ManualPlanId` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].Strategy.EnableManualControl` | bool | no | - | unknown | 0.21 |
| `$[].Strategy.EnableRealTimeControl` | bool | no | - | unknown | 0.21 |
| `$[].PlanForcing` | object | no | length 4 to 4 | unknown | 0.00 |
| `$[].PlanForcing.ForcingActive` | bool | no | - | constant `false` | 0.21 |
| `$[].PlanForcing.ForcedPlanId` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].PlanForcing.ForcedPlanDuration` | integer | no | 0 to 86400 | unknown | 0.21 |
| `$[].PlanForcing.ForcedPlanRunningTime` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].EmergencyPlan` | object | no | length 5 to 5 | unknown | 0.00 |
| `$[].EmergencyPlan.Enable` | bool | no | - | constant `false` | 0.21 |
| `$[].EmergencyPlan.TrafficPlanId` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].EmergencyPlan.DetectorGroupId` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].EmergencyPlan.RequisitionMode` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].EmergencyPlan.Demanded` | bool | no | - | constant `false` | 0.21 |
| `$[].TrafficPlanId` | integer | no | 1 to 5 | unknown | 0.21 |
| `$[].WeekDays` | array | no | length 7 to 7 | unknown | 0.00 |
| `$[].WeekDays[]` | bool | no | - | enumeration {`true`, `false`} | 0.21 |
| `$[].hour` | integer | no | 0 to 22 | unknown | 0.21 |
| `$[].minute` | integer | no | 0 to 30 | unknown | 0.21 |
| `$[].second` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].switchingRule` | integer | no | 0 to 1 | unknown | 0.21 |
| `$[].Enabled` | bool | no | - | constant `true` | 0.21 |
| `$[].StageCount` | integer | no | 2 to 3 | unknown | 0.21 |
| `$[].CycleOffset` | integer | no | 0 to 0 | constant `0` | 0.21 |
| `$[].EnableCoordination` | bool | no | - | constant `true` | 0.21 |
| `$[].EnableActuation` | bool | no | - | constant `false` | 0.21 |
| `$[].EnableAdvancedAdaptative` | bool | no | - | constant `true` | 0.21 |

Examples are withheld: this type has fields marked sensitive.

## Message type `from_device.key_002`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: `to_device.key_002`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `01` | 0.62 |
| `field_01` | 1 | 6 | big-endian | echo | 0.55 |
| `field_02` | 7 | 10 | big-endian | masked (serial) | 0.55 |
| `field_03` | 17 | 1 | big-endian | constant `00` | 0.62 |
| `field_04` | 18 | 22 | big-endian | echo | 0.55 |
| `field_05` | 40 | 1 | big-endian | constant `00` | 0.62 |
| `field_06` | 41 | 3 | big-endian | constant `303032` | 0.55 |
| `field_07` | 44 | 1 | big-endian | constant `00` | 0.62 |
| `field_08` | 45 | 34 | big-endian | echo | 0.55 |
| `field_09` | 79 | 1 | big-endian | constant `00` | 0.62 |
| `field_10` | 80 | 1 | big-endian | constant `30` | 0.55 |
| `field_11` | 81 | 1 | big-endian | constant `00` | 0.62 |
| `field_12` | 82 | 1 | big-endian | constant `30` | 0.55 |
| `field_13` | 83 | 1 | big-endian | constant `00` | 0.62 |
| `field_14` | 84 | 5 | big-endian | size | 0.43 |
| `field_15` | 89 | 1 | big-endian | constant `00` | 0.62 |
| `field_16` | 90 | 56 | big-endian | string (utf8) | 0.55 |
| `field_17` | 146 | 1 | big-endian | constant `00` | 0.62 |
| `field_18` | 147 | 10 | big-endian | timestamp | 0.55 |
| `field_19` | 157 | 1 | big-endian | constant `00` | 0.62 |
| `field_20` | 158 | 8 | big-endian | timestamp | 0.55 |
| `field_21` | 166 | 1 | big-endian | constant `00` | 0.62 |
| `field_22` | 167 | 1 | big-endian | constant `04` | 0.62 |

### JSON body in field `field_16`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 2 to 2 | unknown | 0.00 |
| `$.message` | string | yes | length 7 to 23 | unknown | 0.69 |
| `$.statusCode` | integer | yes | 200 to 400 | unknown | 0.69 |

Examples are withheld: this type has fields marked sensitive.

## Warnings

- High entropy: message #210 bytes 0..256 (5.12 bits per byte), likely encrypted or compressed.
- High entropy: message #211 bytes 0..256 (5.16 bits per byte), likely encrypted or compressed.
- High entropy: message #215 bytes 0..256 (5.09 bits per byte), likely encrypted or compressed.
- High entropy: message #270 bytes 0..256 (5.20 bits per byte), likely encrypted or compressed.
- High entropy: message #278 bytes 0..256 (5.09 bits per byte), likely encrypted or compressed.
- High entropy: message #304 bytes 0..256 (5.06 bits per byte), likely encrypted or compressed.
- High entropy: message #309 bytes 0..256 (5.07 bits per byte), likely encrypted or compressed.
- High entropy: message #310 bytes 0..256 (5.08 bits per byte), likely encrypted or compressed.
- High entropy: message #312 bytes 0..256 (5.05 bits per byte), likely encrypted or compressed.
- High entropy: message #317 bytes 0..256 (5.06 bits per byte), likely encrypted or compressed.
- High entropy: message #319 bytes 0..256 (5.05 bits per byte), likely encrypted or compressed.
- Low confidence: `to_device.key_002.field_00` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_01` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_02` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_03` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_04` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_05` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_06` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_07` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_08` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_09` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_10` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_11` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_12` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_13` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_14` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_15` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_16` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_17` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_18` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_19` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_20` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.key_002.field_21` has confidence 0.62 (below 0.70).
- Low confidence: `to_device.key_002.field_22` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_00` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_01` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_02` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_03` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_04` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_05` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_06` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_07` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_08` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_09` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_10` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_11` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_12` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_13` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_14` has confidence 0.43 (below 0.70).
- Low confidence: `from_device.key_002.field_15` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_16` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_17` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_18` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_19` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_20` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.key_002.field_21` has confidence 0.62 (below 0.70).
- Low confidence: `from_device.key_002.field_22` has confidence 0.62 (below 0.70).
