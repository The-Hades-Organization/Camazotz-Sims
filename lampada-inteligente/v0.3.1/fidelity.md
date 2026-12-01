# Fidelity report

44 exchange(s), simulator against the recording.

## By level

| Level | Check | Passed | Share |
|---|---|---|---|
| N0 | response identical to the recorded one | 28/44 | 63.6% |
| N1 | response equivalent field by field (dynamic fields checked by their rule) | 28/44 | 63.6% |
| N2 | request accepted by the state machine | 44/44 | 100.0% |
| N3 | read returns what was written | - | not measured (the specification has no write-to-read links) |
| N4 | spontaneous messages at the recorded rhythm | 0/65 | 0.0% |

## By message type

| Type | N0 | N1 | N2 | N3 | N4 |
|---|---|---|---|---|---|
| from_device.key_id | - | - | - | - | 0.0% (0/9) |
| from_device.key_method | - | - | - | - | 0.0% (0/56) |
| to_device.key_get_prop | 20.0% (2/10) | 20.0% (2/10) | 100.0% (10/10) | - | - |
| to_device.key_no_such_method | 50.0% (1/2) | 50.0% (1/2) | 100.0% (2/2) | - | - |
| to_device.key_set_bright | 50.0% (3/6) | 50.0% (3/6) | 100.0% (6/6) | - | - |
| to_device.key_set_ct_abx | 100.0% (4/4) | 100.0% (4/4) | 100.0% (4/4) | - | - |
| to_device.key_set_hsv | 100.0% (2/2) | 100.0% (2/2) | 100.0% (2/2) | - | - |
| to_device.key_set_name | 100.0% (4/4) | 100.0% (4/4) | 100.0% (4/4) | - | - |
| to_device.key_set_power | 33.3% (2/6) | 33.3% (2/6) | 100.0% (6/6) | - | - |
| to_device.key_set_rgb | 100.0% (4/4) | 100.0% (4/4) | 100.0% (4/4) | - | - |
| to_device.key_start_cf | 100.0% (2/2) | 100.0% (2/2) | 100.0% (2/2) | - | - |
| to_device.key_stop_cf | 100.0% (2/2) | 100.0% (2/2) | 100.0% (2/2) | - | - |
| to_device.key_toggle | 100.0% (2/2) | 100.0% (2/2) | 100.0% (2/2) | - | - |

## Response for the right request (`request_keyed`)

Recorded requests replayed in shuffled order (seed 42): share of responses with the body and shape recorded for that same request.

| Type | Right response |
|---|---|
| (total) | 77.8% (28/36) |
| to_device.key_get_prop | 33.3% (2/6) |
| to_device.key_no_such_method | 100.0% (1/1) |
| to_device.key_set_bright | 75.0% (3/4) |
| to_device.key_set_ct_abx | 100.0% (4/4) |
| to_device.key_set_hsv | 100.0% (2/2) |
| to_device.key_set_name | 100.0% (4/4) |
| to_device.key_set_power | 40.0% (2/5) |
| to_device.key_set_rgb | 100.0% (4/4) |
| to_device.key_start_cf | 100.0% (2/2) |
| to_device.key_stop_cf | 100.0% (2/2) |
| to_device.key_toggle | 100.0% (2/2) |

## Field divergences (10 of 27 shown)

- #0 `?`.`<response>` (Missing): candidate answered where the reference did not
- #1 `from_device.key_id`.`<length>` (Length)
- #1 `from_device.key_id`.`field_01` (Value)
- #1 `from_device.key_id`.`field_02` (Value)
- #1 `from_device.key_id`.`field_03` (Value)
- #1 `from_device.key_id`.`field_04` (Value)
- #2 `?`.`<response>` (Missing): candidate answered where the reference did not
- #3 `from_device.key_id`.`<length>` (Length)
- #3 `from_device.key_id`.`field_01` (Value)
- #3 `from_device.key_id`.`bytes[21..34]` (Value)

## Spontaneous messages (N4)

| Type | Recorded | Simulated | Recorded ms | Simulated ms | Within tolerance |
|---|---|---|---|---|---|
| from_device.key_id | 9 | 0 | 3927 | - | no |
| from_device.key_method | 56 | 48 | 512 | 649 | no |

Warning: `from_device.key_id`.`bytes[21..34]`: bytes outside every field compared by equality

Warning: `from_device.key_id`.`bytes[21..26]`: bytes outside every field compared by equality

Warning: `from_device.key_id`.`bytes[21..27]`: bytes outside every field compared by equality

Warning: `from_device.key_id`.`bytes[21..62]`: bytes outside every field compared by equality

Warning: `from_device.key_id`.`bytes[21..58]`: bytes outside every field compared by equality

Warning: `from_device.key_id`.`bytes[21..28]`: bytes outside every field compared by equality

Note: N3 not measured: the specification has no write-to-read links
