# Fidelity report

2252 exchange(s), simulator against the recording.

4 exchange(s) had no recorded response and no simulated one; they are left out of N0 and N1.

## By level

| Level | Check | Passed | Share |
|---|---|---|---|
| N0 | response identical to the recorded one | 2248/2248 | 100.0% |
| N1 | response equivalent field by field (dynamic fields checked by their rule) | 2248/2248 | 100.0% |
| N2 | request accepted by the state machine | 2249/2252 | 99.9% |
| N3 | read returns what was written | - | not measured (the specification has no write-to-read links) |
| N4 | spontaneous messages at the recorded rhythm | - | not measured (the recording has no unprompted device messages) |

## By message type

| Type | N0 | N1 | N2 | N3 | N4 |
|---|---|---|---|---|---|
| to_device.t01 | 100.0% (172/172) | 100.0% (172/172) | 99.4% (173/174) | - | - |
| to_device.t02 | 100.0% (1810/1810) | 100.0% (1810/1810) | 100.0% (1810/1810) | - | - |
| to_device.t03 | 100.0% (190/190) | 100.0% (190/190) | 100.0% (190/190) | - | - |
| to_device.t04 | 100.0% (76/76) | 100.0% (76/76) | 97.4% (76/78) | - | - |

## Response for the right request (`request_keyed`)

Recorded requests replayed in shuffled order (seed 42): share of responses with the body and shape recorded for that same request.

| Type | Right response |
|---|---|
| (total) | 100.0% (2248/2248) |
| to_device.t01 | 100.0% (172/172) |
| to_device.t02 | 100.0% (1810/1810) |
| to_device.t03 | 100.0% (190/190) |
| to_device.t04 | 100.0% (76/76) |

## State deviations (3)

- #1125 `to_device.t04` in state `s4`: unexpected_type
- #1126 `to_device.t01` in state `s4`: unexpected_type
- #2251 `to_device.t04` in state `s4`: unexpected_type

Warning: `from_device.t01`.`field_00`: unknown field compared by equality

Warning: `from_device.t01`.`bytes[49..92]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..178]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..176]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..276]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..306]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..90]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..135]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..196]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..238]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..110]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..143]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..83]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..74]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..146]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..266]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..77]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..93]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..122]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..115]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..69]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..315]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..147]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..51]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..265]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..264]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..129]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..158]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..200]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..131]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..111]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..72]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..60]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..88]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..85]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..50]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..120]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..58]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..335]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..252]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..324]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..277]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..52]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..263]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..248]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..87]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..337]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..55]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..54]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..295]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..294]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..53]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..67]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..273]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..359]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..181]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..56]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..251]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..258]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..242]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..123]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..184]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..66]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..407]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..404]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..61]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..62]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..275]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..68]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..70]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..63]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..327]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..283]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..65]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..301]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..299]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..308]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..286]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..610]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..544]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..355]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..243]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..116]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..141]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..104]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..95]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..73]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..75]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..171]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..102]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..91]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..80]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..133]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..118]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..239]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..64]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..287]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..262]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..84]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..71]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..406]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..403]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..182]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..317]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..536]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..145]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..136]`: bytes outside every field compared by equality

Warning: `from_device.t01`.`bytes[49..59]`: bytes outside every field compared by equality

Note: N4 not measured: the recording has no unprompted device messages

Note: N3 not measured: the specification has no write-to-read links
