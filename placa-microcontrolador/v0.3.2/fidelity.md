# Fidelity report

176 exchange(s), simulator against the recording.

## By level

| Level | Check | Passed | Share |
|---|---|---|---|
| N0 | response identical to the recorded one | 27/176 | 15.3% |
| N1 | response equivalent field by field (dynamic fields checked by their rule) | 27/176 | 15.3% |
| N2 | request accepted by the state machine | 176/176 | 100.0% |
| N3 | read returns what was written | - | not measured (the specification has no write-to-read links) |
| N4 | spontaneous messages at the recorded rhythm | 2/7224 | 0.0% |

## By message type

| Type | N0 | N1 | N2 | N3 | N4 |
|---|---|---|---|---|---|
| from_device.op_0x90 | - | - | - | - | 100.0% (2/2) |
| from_device.op_0xe0 | - | - | - | - | 0.0% (0/7156) |
| from_device.op_0xf0 | - | - | - | - | 0.0% (0/66) |
| to_device.op_0x80 | 0.0% (0/2) | 0.0% (0/2) | 100.0% (2/2) | - | - |
| to_device.op_0x91 | 0.0% (0/8) | 0.0% (0/8) | 100.0% (8/8) | - | - |
| to_device.op_0xc0 | 50.0% (2/4) | 50.0% (2/4) | 100.0% (4/4) | - | - |
| to_device.op_0xd0 | 0.0% (0/4) | 0.0% (0/4) | 100.0% (4/4) | - | - |
| to_device.op_0xdf | 0.0% (0/2) | 0.0% (0/2) | 100.0% (2/2) | - | - |
| to_device.op_0xe9 | 0.0% (0/6) | 0.0% (0/6) | 100.0% (6/6) | - | - |
| to_device.op_0xf0 | 17.1% (14/82) | 17.1% (14/82) | 100.0% (82/82) | - | - |
| to_device.op_0xf1 | 0.0% (0/2) | 0.0% (0/2) | 100.0% (2/2) | - | - |
| to_device.op_0xf4 | 31.2% (10/32) | 31.2% (10/32) | 100.0% (32/32) | - | - |
| to_device.op_0xf5 | 0.0% (0/4) | 0.0% (0/4) | 100.0% (4/4) | - | - |
| to_device.op_0xf9 | 0.0% (0/6) | 0.0% (0/6) | 100.0% (6/6) | - | - |
| to_device.op_0xff | 4.2% (1/24) | 4.2% (1/24) | 100.0% (24/24) | - | - |

## Response for the right request (`request_keyed`)

Recorded requests replayed in shuffled order (seed 42): share of responses with the body and shape recorded for that same request.

| Type | Right response |
|---|---|
| (total) | 100.0% (27/27) |
| to_device.op_0xc0 | 100.0% (2/2) |
| to_device.op_0xf0 | 100.0% (14/14) |
| to_device.op_0xf4 | 100.0% (10/10) |
| to_device.op_0xff | 100.0% (1/1) |

## Field divergences (10 of 149 shown)

- #0 `?`.`<response>` (Missing): candidate answered where the reference did not
- #1 `?`.`<response>` (Missing): candidate answered where the reference did not
- #2 `?`.`<response>` (Missing): candidate answered where the reference did not
- #3 `?`.`<response>` (Missing): candidate answered where the reference did not
- #4 `?`.`<response>` (Missing): candidate answered where the reference did not
- #5 `?`.`<response>` (Missing): candidate answered where the reference did not
- #6 `?`.`<response>` (Missing): candidate answered where the reference did not
- #7 `?`.`<response>` (Missing): candidate answered where the reference did not
- #8 `?`.`<response>` (Missing): candidate answered where the reference did not
- #9 `?`.`<response>` (Missing): candidate answered where the reference did not

## Spontaneous messages (N4)

| Type | Recorded | Simulated | Recorded ms | Simulated ms | Within tolerance |
|---|---|---|---|---|---|
| from_device.op_0x90 | 2 | 2 | 38250 | 38250 | yes |
| from_device.op_0xe0 | 7156 | 0 | 9 | - | no |
| from_device.op_0xf0 | 66 | 51 | 1299 | 1651 | no |

Note: N3 not measured: the specification has no write-to-read links
