# Fidelity report

625 exchange(s), simulator against the recording.

## By level

| Level | Check | Passed | Share |
|---|---|---|---|
| N0 | response identical to the recorded one | 625/625 | 100.0% |
| N1 | response equivalent field by field (dynamic fields checked by their rule) | 625/625 | 100.0% |
| N2 | request accepted by the state machine | 625/625 | 100.0% |
| N3 | read returns what was written | - | not measured (the specification has no write-to-read links) |
| N4 | spontaneous messages at the recorded rhythm | - | not measured (the recording has no unprompted device messages) |

## By message type

| Type | N0 | N1 | N2 | N3 | N4 |
|---|---|---|---|---|---|
| to_device.t01 | 100.0% (451/451) | 100.0% (451/451) | 100.0% (451/451) | - | - |
| to_device.t02 | 100.0% (126/126) | 100.0% (126/126) | 100.0% (126/126) | - | - |
| to_device.t03 | 100.0% (48/48) | 100.0% (48/48) | 100.0% (48/48) | - | - |

## Response for the right request (`request_keyed`)

Recorded requests replayed in shuffled order (seed 42): share of responses with the body and shape recorded for that same request.

| Type | Right response |
|---|---|
| (total) | 100.0% (625/625) |
| to_device.t01 | 100.0% (451/451) |
| to_device.t02 | 100.0% (126/126) |
| to_device.t03 | 100.0% (48/48) |

Warning: `from_device.t01`.`field_00`: unknown field compared by equality

Warning: `from_device.t01`.`bytes[135..549]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..475]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..563]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..480]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..648]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..401]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..531]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..484]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..538]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..508]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..559]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..443]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..222]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..502]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..476]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..487]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..491]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..485]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..488]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..495]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..380]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..194]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..193]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..196]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..494]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..263]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..498]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..496]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..500]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..244]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..164]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..233]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..1335]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..1187]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..1186]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..1185]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..548]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..562]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..509]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..560]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..552]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..582]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..315]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..483]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..524]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..158]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..199]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..266]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..253]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..501]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..254]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..163]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..173]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..497]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..400]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..537]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..446]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..474]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..530]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..507]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..525]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..200]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..195]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..503]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..252]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..504]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[135..647]`: bytes outside every field compared by equality

Note: N4 not measured: the recording has no unprompted device messages

Note: N3 not measured: the specification has no write-to-read links
