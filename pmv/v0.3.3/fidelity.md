# Fidelity report

614 exchange(s), simulator against the recording.

## By level

| Level | Check | Passed | Share |
|---|---|---|---|
| N0 | response identical to the recorded one | 614/614 | 100.0% |
| N1 | response equivalent field by field (dynamic fields checked by their rule) | 614/614 | 100.0% |
| N2 | request accepted by the state machine | 614/614 | 100.0% |
| N3 | read returns what was written | - | not measured (the specification has no write-to-read links) |
| N4 | spontaneous messages at the recorded rhythm | - | not measured (the recording has no unprompted device messages) |

## By message type

| Type | N0 | N1 | N2 | N3 | N4 |
|---|---|---|---|---|---|
| to_device.t01 | 100.0% (445/445) | 100.0% (445/445) | 100.0% (445/445) | - | - |
| to_device.t02 | 100.0% (121/121) | 100.0% (121/121) | 100.0% (121/121) | - | - |
| to_device.t03 | 100.0% (48/48) | 100.0% (48/48) | 100.0% (48/48) | - | - |

## Response for the right request (`request_keyed`)

Recorded requests replayed in shuffled order (seed 42): share of responses with the body and shape recorded for that same request.

| Type | Right response |
|---|---|
| (total) | 100.0% (614/614) |
| to_device.t01 | 100.0% (445/445) |
| to_device.t02 | 100.0% (121/121) |
| to_device.t03 | 100.0% (48/48) |

Warning: `from_device.t01`.`field_00`: unknown field compared by equality

Warning: `from_device.t01`.`bytes[134..548]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..475]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..474]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..562]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..480]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..648]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..401]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..531]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..485]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..538]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..509]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..560]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..443]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..222]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..502]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..476]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..487]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..491]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..488]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..495]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..380]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..194]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..494]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..193]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..196]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..263]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..498]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..496]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..500]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..244]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..164]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..233]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..1335]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..1187]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..1186]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..1185]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..549]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..530]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..552]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..582]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..315]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..483]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..525]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..157]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..200]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..266]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..253]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..508]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..559]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..446]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..501]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..254]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..173]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..563]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..497]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..484]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..135]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..547]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..647]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..400]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..158]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..503]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..537]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..504]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..262]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[134..163]`: bytes outside every field compared by equality

Note: N4 not measured: the recording has no unprompted device messages

Note: N3 not measured: the specification has no write-to-read links
