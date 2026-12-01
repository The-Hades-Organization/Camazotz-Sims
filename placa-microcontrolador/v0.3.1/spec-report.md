# Protocol report: `unnamed`

## Overview

| | |
|---|---|
| Transport | TCP |
| Port | unknown |
| Framing | status byte and 7-bit data, blocks from 0xf0 to 0xf7 |
| Device role | server (the client connects to the device) |
| Message types | 15 (12 requests, 3 responses) |

## Expected fidelity

No response carries a fidelity record yet, so no level is claimed.

## Conversation states

4 states and 16 transitions from 1 session(s), k = 2, confidence 0.21. The initial state is `s0`.

- a single session: the automaton generalises only from the repetition inside it

```mermaid
flowchart LR
    start(( )) --> n_s0
    n_s0(("s0 (loop) (end x1)"))
    n_s1(["s1 (loop)"])
    n_s2(["s2 (loop)"])
    n_s3(["s3 (loop)"])
    n_s0 -->|"← from_device.op_0xf0 x66 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0xff x24 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0xf9 x6 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0xf0 x82 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0xf4 x32 [loop]"| n_s0
    n_s0 -->|"← from_device.op_0xe0 x6896 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0x91 x8 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0xf5 x4 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0xe9 x6 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0xd0 x2 [loop]"| n_s1
    n_s0 -->|"→ to_device.op_0xc0 x4 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0xf1 x2 [loop]"| n_s0
    n_s0 -->|"→ to_device.op_0xdf x2 [loop]"| n_s2
    n_s1 -->|"← from_device.op_0x90 x2 [loop]"| n_s3
    n_s2 -->|"→ to_device.op_0x80 x2 [loop]"| n_s0
    n_s3 -->|"→ to_device.op_0xd0 x2 [loop]"| n_s0
```

## Message type `to_device.op_0xff`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xff
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `ff` | 0.90 |

Examples from the evidence:

```text
#6964: ff
#6992: ff
#7022: ff
```

## Message type `to_device.op_0xf9`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xf9
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `f9` | 0.67 |

Examples from the evidence:

```text
#6965: f9
#7043: f9
#7051: f9
```

## Message type `to_device.op_0xf0`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xf0
- Answered by: `from_device.op_0xf0`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `f0` | 0.90 |
| `field_01` | 1 | 1 | big-endian | unknown | 0.60 |
| `field_02` | 122 | 1 | big-endian | constant `f7` | 0.90 |

### Selectors

| Source | Echoed | Distinct values | Coverage | Confidence |
|---|---|---|---|---|
| field field_01 | no | 4 | 0.67 | 0.75 |

Examples from the evidence:

```text
#6966: f0 79 f7
#6967: f0 6b f7
#6968: f0 69 f7
```

## Message type `to_device.op_0xf4`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xf4
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `f4` | 0.90 |
| `field_01` | 1 | 2 | big-endian | unknown | 0.56 |

Examples from the evidence:

```text
#6976: f4 0d 01
#6978: f4 02 00
#6980: f4 02 0b
```

## Message type `to_device.op_0x91`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0x91
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `91` | 0.76 |
| `field_01` | 1 | 1 | big-endian | unknown | 0.67 |
| `field_02` | 2 | 1 | big-endian | constant `00` | 0.76 |

Examples from the evidence:

```text
#6994: 91 20 00
#6996: 91 00 00
#7003: 91 01 00
```

## Message type `to_device.op_0xf5`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xf5
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `f5` | 0.54 |
| `field_01` | 1 | 1 | big-endian | constant `0d` | 0.54 |
| `field_02` | 2 | 1 | big-endian | unknown | 0.48 |

Examples from the evidence:

```text
#6998: f5 0d 01
#7000: f5 0d 00
#7062: f5 0d 01
```

## Message type `to_device.op_0xe9`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xe9
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `e9` | 0.67 |
| `field_01` | 1 | 2 | big-endian | unknown | 0.42 |

Examples from the evidence:

```text
#7007: e9 00 01
#7009: e9 7f 01
#7011: e9 00 00
```

## Message type `to_device.op_0xd0`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xd0
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `d0` | 0.54 |
| `field_01` | 1 | 1 | big-endian | unknown | 0.48 |

Examples from the evidence:

```text
#7020: d0 01
#7021: d0 00
#7092: d0 01
```

## Message type `to_device.op_0xc0`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xc0
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `c0` | 0.54 |
| `field_01` | 1 | 1 | big-endian | unknown | 0.48 |

Examples from the evidence:

```text
#7024: c0 01
#7028: c0 00
#7096: c0 01
```

## Message type `to_device.op_0xf1`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xf1
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `f1` | 0.33 |

Examples from the evidence:

```text
#7045: f1
#7133: f1
```

## Message type `to_device.op_0xdf`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0xdf
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `df` | 0.33 |
| `field_01` | 1 | 1 | big-endian | constant `01` | 0.33 |

Examples from the evidence:

```text
#7049: df 01
#7137: df 01
```

## Message type `to_device.op_0x80`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0x80
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `80` | 0.33 |

Examples from the evidence:

```text
#7050: 80
#7138: 80
```

## Message type `from_device.op_0xf0`

- Direction: device to client
- Role: response
- Opcode: offset 0, width 1, big-endian, mask 0xf0, value 0xf0
- Responds to: `to_device.op_0xf0`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | enumeration {240, 249} | 0.90 |
| `field_01` | 1 | 1 | big-endian | unknown | 0.60 |
| `field_02` | 194 | 1 | big-endian | enumeration {5, 247} | 0.80 |

Examples from the evidence:

```text
#0: f9 02 05
#1: f0 79 02 05 53 00 74 00 61 00 6e 00 64 00 61 00 72 00 64 00 46 00 69 00 72 00 6d 00 61 00 74 00 61 00 2e 00 69 00 6e 00 6f 00 f7
#2: f9 02 05
```

## Message type `from_device.op_0xe0`

- Direction: device to client
- Role: response
- Opcode: offset 0, width 1, big-endian, mask 0xf0, value 0xe0
- Responds to: unknown

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `e0` | 0.90 |
| `field_01` | 1 | 2 | big-endian | constant `0000` | 0.90 |

Examples from the evidence:

```text
#15: e0 00 00
#79: e0 00 00
#143: e0 00 00
```

## Message type `from_device.op_0x90`

- Direction: device to client
- Role: response
- Opcode: offset 0, width 1, big-endian, mask 0xf0, value 0x90
- Responds to: unknown

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `90` | 0.33 |
| `field_01` | 1 | 2 | big-endian | constant `0400` | 0.33 |

Examples from the evidence:

```text
#1474: 90 04 00
#4930: 90 04 00
```

## Warnings

- Low confidence: `to_device.op_0xf9.field_00` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.op_0xf0.field_01` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.op_0xf4.field_01` has confidence 0.56 (below 0.70).
- Low confidence: `to_device.op_0x91.field_01` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.op_0xf5.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.op_0xf5.field_01` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.op_0xf5.field_02` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.op_0xe9.field_00` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.op_0xe9.field_01` has confidence 0.42 (below 0.70).
- Low confidence: `to_device.op_0xd0.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.op_0xd0.field_01` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_01` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.op_0xf1.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.op_0xdf.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.op_0xdf.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.op_0x80.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `from_device.op_0xf0.field_01` has confidence 0.60 (below 0.70).
- Low confidence: `from_device.op_0x90.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `from_device.op_0x90.field_01` has confidence 0.33 (below 0.70).
- Unexplained fields: `to_device.op_0xf0` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.op_0xf4` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.op_0x91` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.op_0xf5` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.op_0xe9` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.op_0xd0` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.op_0xc0` has 1 field(s) of class `unknown`.
- Unexplained fields: `from_device.op_0xf0` has 1 field(s) of class `unknown`.
- Unexplained messages: 144 not covered by any type (#0, #1, #2, #3, #5, #6, #7, #8, #9, #10, #11, #12, #13, #14, #197, #742, #1104, #1286, #1464, #1465, #1466, #1467, #1468, #1469, #1470, #1471, #1472, #1473, #3404, #3405, #3406, #3407, #3408, #3409, #3410, #3411, #3412, #3413, #3414, #3415, #3416, #3417, #3610, #4173, #4552, #4741, #4928, #4929, #6947, #6948, #6949, #6950, #6951, #6952, #6953, #6954, #6955, #6957, #6958, #6959, #6960, #6961, #6962, #6963, #6966, #6967, #6968, #6970, #6971, #6972, #6973, #6974, #6977, #6979, #6981, #6983, #6985, #6986, #6988, #6990, #6995, #6997, #6999, #7001, #7004, #7008, #7010, #7012, #7014, #7015, #7016, #7017, #7025, #7026, #7027, #7029, #7031, #7032, #7035, #7036, #7037, #7042, #7046, #7047, #7053, #7054, #7059, #7061, #7063, #7065, #7068, #7071, #7073, #7075, #7077, #7079, #7080, #7082, #7084, #7087, #7088, #7089, #7097, #7098, #7099, #7101, #7106, #7111, #7113, #7115, #7117, #7118, #7119, #7120, #7123, #7124, #7125, #7127, #7128, #7129, #7130, #7131, #7134, #7135).
