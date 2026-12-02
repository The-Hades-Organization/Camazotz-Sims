# Fidelity report

64 exchange(s), simulator against the recording.

## By level

| Level | Check | Passed | Share |
|---|---|---|---|
| N0 | response identical to the recorded one | 55/64 | 85.9% |
| N1 | response equivalent field by field (dynamic fields checked by their rule) | 55/64 | 85.9% |
| N2 | request accepted by the state machine | 64/64 | 100.0% |
| N3 | read returns what was written | - | not measured (the specification has no write-to-read links) |
| N4 | spontaneous messages at the recorded rhythm | - | not measured (the recording has no unprompted device messages) |

## By message type

| Type | N0 | N1 | N2 | N3 | N4 |
|---|---|---|---|---|---|
| to_device.op_0x80 | 100.0% (18/18) | 100.0% (18/18) | 100.0% (18/18) | - | - |
| to_device.op_0x90 | 77.5% (31/40) | 77.5% (31/40) | 100.0% (40/40) | - | - |
| to_device.op_0xa0 | 100.0% (2/2) | 100.0% (2/2) | 100.0% (2/2) | - | - |
| to_device.op_0xc0 | 100.0% (4/4) | 100.0% (4/4) | 100.0% (4/4) | - | - |

## Response for the right request (`request_keyed`)

Recorded requests replayed in shuffled order (seed 42): share of responses with the body and shape recorded for that same request.

| Type | Right response |
|---|---|
| (total) | 79.7% (51/64) |
| to_device.op_0x80 | 77.8% (14/18) |
| to_device.op_0x90 | 77.5% (31/40) |
| to_device.op_0xa0 | 100.0% (2/2) |
| to_device.op_0xc0 | 100.0% (4/4) |

## Field divergences (10 of 24 shown)

- #4 `from_device.op_0x90`.`field_08` (Value)
- #4 `from_device.op_0x90`.`bytes[38..265]` (Value)
- #4 `from_device.op_0x90`.`bytes[267..598]` (Value)
- #31 `from_device.op_0x90`.`field_08` (Value)
- #31 `from_device.op_0x90`.`bytes[38..265]` (Value)
- #31 `from_device.op_0x90`.`bytes[267..598]` (Value)
- #33 `from_device.op_0x90`.`field_08` (Value)
- #33 `from_device.op_0x90`.`bytes[38..265]` (Value)
- #33 `from_device.op_0x90`.`bytes[267..598]` (Value)
- #36 `from_device.op_0x90`.`field_08` (Value)

## Fallbacks to replay

- `to_device.op_0x90`: plan_did_not_reproduce (40x)

Warning: `from_device.op_0x90`.`field_07`: unknown field compared by equality

Warning: `from_device.op_0x90`.`bytes[38..265]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[267..598]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[38..49]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[38..45]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[38..47]`: bytes outside every field compared by equality

Warning: `from_device.op_0x80`.`field_05`: unknown field compared by equality

Warning: `from_device.op_0x80`.`bytes[45..71]`: bytes outside every field compared by equality

Warning: `from_device.op_0x80`.`bytes[45..84]`: bytes outside every field compared by equality

Warning: `from_device.op_0x80`.`bytes[45..260]`: bytes outside every field compared by equality

Warning: `from_device.op_0x80`.`bytes[45..47]`: bytes outside every field compared by equality

Warning: `from_device.op_0x80`.`bytes[45..52]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[38..62]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[38..54]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[38..86]`: bytes outside every field compared by equality

Warning: `from_device.op_0x80`.`bytes[45..112]`: bytes outside every field compared by equality

Warning: `from_device.op_0x80`.`bytes[45..1512]`: bytes outside every field compared by equality

Warning: `from_device.op_0x80`.`bytes[45..544]`: bytes outside every field compared by equality

Warning: `from_device.op_0xc0`.`field_06`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_09`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_12`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_14`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_17`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_20`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_23`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_26`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_29`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_32`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`field_35`: unknown field compared by equality

Warning: `from_device.op_0xc0`.`bytes[23..26]`: bytes outside every field compared by equality

Warning: `from_device.op_0xc0`.`bytes[34..36]`: bytes outside every field compared by equality

Warning: `from_device.op_0xc0`.`bytes[47..64]`: bytes outside every field compared by equality

Warning: `from_device.op_0xc0`.`bytes[97..100]`: bytes outside every field compared by equality

Warning: `from_device.op_0xc0`.`bytes[104..109]`: bytes outside every field compared by equality

Warning: `from_device.op_0xc0`.`bytes[104..112]`: bytes outside every field compared by equality

Warning: `from_device.op_0xc0`.`bytes[116..121]`: bytes outside every field compared by equality

Warning: `from_device.op_0xc0`.`bytes[142..144]`: bytes outside every field compared by equality

Warning: `from_device.op_0xc0`.`bytes[151..157]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[38..80]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[38..40]`: bytes outside every field compared by equality

Warning: `from_device.op_0x90`.`bytes[267..596]`: bytes outside every field compared by equality

Note: N4 not measured: the recording has no unprompted device messages

Note: N3 not measured: the specification has no write-to-read links
