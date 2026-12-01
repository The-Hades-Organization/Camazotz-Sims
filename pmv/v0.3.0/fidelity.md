# Fidelity report

603 exchange(s), simulator against the recording.

## By level

| Level | Check | Passed | Share |
|---|---|---|---|
| N0 | response identical to the recorded one | 439/603 | 72.8% |
| N1 | response equivalent field by field (dynamic fields checked by their rule) | 439/603 | 72.8% |
| N2 | request accepted by the state machine | 440/603 | 73.0% |
| N3 | read returns what was written | - | not measured (the specification has no write-to-read links) |
| N4 | spontaneous messages at the recorded rhythm | - | not measured (the recording has no unprompted device messages) |

## By message type

| Type | N0 | N1 | N2 | N3 | N4 |
|---|---|---|---|---|---|
| to_device.t01 | 100.0% (439/439) | 100.0% (439/439) | 81.1% (356/439) | - | - |
| to_device.t02 | 0.0% (0/116) | 0.0% (0/116) | 50.0% (58/116) | - | - |
| to_device.t03 | 0.0% (0/48) | 0.0% (0/48) | 54.2% (26/48) | - | - |

## Response for the right request (`request_keyed`)

Recorded requests replayed in shuffled order (seed 42): share of responses with the body and shape recorded for that same request.

| Type | Right response |
|---|---|
| (total) | 72.8% (439/603) |
| to_device.t01 | 100.0% (439/439) |
| to_device.t02 | 0.0% (0/116) |
| to_device.t03 | 0.0% (0/48) |

## State deviations (163)

- #4 `to_device.t02` in state `s1`: unexpected_type
- #5 `to_device.t01` in state `s1`: unexpected_type
- #11 `to_device.t02` in state `s1`: unexpected_type
- #12 `to_device.t01` in state `s1`: unexpected_type
- #15 `to_device.t02` in state `s1`: unexpected_type
- #16 `to_device.t01` in state `s1`: unexpected_type
- #18 `to_device.t01` in state `s1`: unexpected_type
- #20 `to_device.t01` in state `s1`: unexpected_type
- #35 `to_device.t01` in state `s1`: unexpected_type
- #124 `to_device.t02` in state `s1`: unexpected_type

## Field divergences (10 of 164 shown)

- #3 `?`.`<response>` (Missing): candidate did not answer
- #4 `?`.`<response>` (Missing): candidate did not answer
- #10 `?`.`<response>` (Missing): candidate did not answer
- #11 `?`.`<response>` (Missing): candidate did not answer
- #14 `?`.`<response>` (Missing): candidate did not answer
- #15 `?`.`<response>` (Missing): candidate did not answer
- #17 `?`.`<response>` (Missing): candidate did not answer
- #19 `?`.`<response>` (Missing): candidate did not answer
- #34 `?`.`<response>` (Missing): candidate did not answer
- #123 `?`.`<response>` (Missing): candidate did not answer

Warning: `from_device.t01`.`field_00`: unknown field compared by equality

Warning: `from_device.t01`.`bytes[549..563]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..648]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1335]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1187]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1186]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1185]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..647]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..582]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..562]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1334]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1184]`: bytes outside every field compared by equality

Note: N4 not measured: the recording has no unprompted device messages

Note: N3 not measured: the specification has no write-to-read links
