# Fidelity report

590 exchange(s), simulator against the recording.

## By level

| Level | Check | Passed | Share |
|---|---|---|---|
| N0 | response identical to the recorded one | 590/590 | 100.0% |
| N1 | response equivalent field by field (dynamic fields checked by their rule) | 590/590 | 100.0% |
| N2 | request accepted by the state machine | 590/590 | 100.0% |
| N3 | read returns what was written | - | not measured (the specification has no write-to-read links) |
| N4 | spontaneous messages at the recorded rhythm | - | not measured (the recording has no unprompted device messages) |

## By message type

| Type | N0 | N1 | N2 | N3 | N4 |
|---|---|---|---|---|---|
| to_device.t01 | 100.0% (421/421) | 100.0% (421/421) | 100.0% (421/421) | - | - |
| to_device.t02 | 100.0% (121/121) | 100.0% (121/121) | 100.0% (121/121) | - | - |
| to_device.t03 | 100.0% (48/48) | 100.0% (48/48) | 100.0% (48/48) | - | - |

## Response for the right request (`request_keyed`)

Recorded requests replayed in shuffled order (seed 42): share of responses with the body and shape recorded for that same request.

| Type | Right response |
|---|---|
| (total) | 100.0% (590/590) |
| to_device.t01 | 100.0% (421/421) |
| to_device.t02 | 100.0% (121/121) |
| to_device.t03 | 100.0% (48/48) |

Warning: `from_device.t01`.`field_00`: unknown field compared by equality

Warning: `from_device.t01`.`bytes[549..563]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..648]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..560]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1335]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1187]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1185]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..552]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..582]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..562]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..559]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1186]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[549..1184]`: bytes outside every field compared by equality

Note: N4 not measured: the recording has no unprompted device messages

Note: N3 not measured: the specification has no write-to-read links
