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
    n_s0 -->|"← from_device.op_0xe0 x7183 [loop]"| n_s0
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
#7251: ff
#7279: ff
#7309: ff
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
#7252: f9
#7330: f9
#7338: f9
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
#7253: f0 79 f7
#7254: f0 6b f7
#7255: f0 69 f7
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
#7263: f4 0d 01
#7265: f4 02 00
#7267: f4 02 0b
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
#7281: 91 20 00
#7283: 91 00 00
#7290: 91 01 00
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
#7285: f5 0d 01
#7287: f5 0d 00
#7349: f5 0d 01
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
#7294: e9 00 01
#7296: e9 7f 01
#7298: e9 00 00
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
#7307: d0 01
#7308: d0 00
#7379: d0 01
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
#7311: c0 01
#7315: c0 00
#7383: c0 01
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
#7332: f1
#7420: f1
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
#7336: df 01
#7424: df 01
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
#7337: 80
#7425: 80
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
#1527: 90 04 00
#5169: 90 04 00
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
- Unexplained messages: 144 not covered by any type (#0, #1, #2, #3, #5, #6, #7, #8, #9, #10, #11, #12, #13, #14, #202, #766, #1138, #1327, #1517, #1518, #1519, #1520, #1521, #1522, #1523, #1524, #1525, #1526, #3608, #3609, #3610, #3611, #3612, #3613, #3614, #3615, #3616, #3617, #3618, #3619, #3620, #3621, #3813, #4393, #4780, #4973, #5167, #5168, #7234, #7235, #7236, #7237, #7238, #7239, #7240, #7241, #7242, #7244, #7245, #7246, #7247, #7248, #7249, #7250, #7253, #7254, #7255, #7257, #7258, #7259, #7260, #7261, #7264, #7266, #7268, #7270, #7272, #7273, #7275, #7277, #7282, #7284, #7286, #7288, #7291, #7295, #7297, #7299, #7301, #7302, #7303, #7304, #7312, #7313, #7314, #7316, #7318, #7319, #7322, #7323, #7324, #7329, #7333, #7334, #7340, #7341, #7346, #7348, #7350, #7352, #7355, #7358, #7360, #7362, #7364, #7366, #7367, #7369, #7371, #7374, #7375, #7376, #7384, #7385, #7386, #7388, #7393, #7398, #7400, #7402, #7404, #7405, #7406, #7407, #7410, #7411, #7412, #7414, #7415, #7416, #7417, #7418, #7421, #7422).
