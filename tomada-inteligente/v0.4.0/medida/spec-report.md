# Protocol report: `target-04`

## Overview

| | |
|---|---|
| Transport | TCP |
| Port | unknown |
| Framing | length prefix at offset 0, 4 byte(s), big-endian, counts the bytes after the field |
| Device role | server (the client connects to the device) |
| Message types | 8 (4 requests, 4 responses) |

## Expected fidelity

No response carries a fidelity record yet, so no level is claimed.

## Conversation states

6 states and 8 transitions from 64 session(s), k = 2, confidence 1.00. The initial state is `s0`.

```mermaid
flowchart LR
    start(( )) --> n_s0
    n_s0(["s0"])
    n_s1(["s1"])
    n_s2(["s2"])
    n_s3(["s3"])
    n_s4(["s4"])
    n_s5(("s5 (end x64)"))
    n_s0 -->|"→ to_device.op_0x90 x40"| n_s1
    n_s0 -->|"→ to_device.op_0x80 x18"| n_s2
    n_s0 -->|"→ to_device.op_0xc0 x4"| n_s3
    n_s0 -->|"→ to_device.op_0xa0 x2"| n_s4
    n_s1 -->|"← from_device.op_0x90 x40 [closing]"| n_s5
    n_s2 -->|"← from_device.op_0x80 x18 [closing]"| n_s5
    n_s3 -->|"← from_device.op_0xc0 x4 [closing]"| n_s5
    n_s4 -->|"← from_device.op_0xa0 x2 [closing]"| n_s5
```

## Message type `to_device.op_0x90`

- Direction: client to device
- Role: request
- Opcode: offset 10, width 1, big-endian, mask 0xf0, value 0x90
- Answered by: `from_device.op_0x90`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 2 | big-endian | constant `0000` | 0.90 |
| `field_01` | 2 | 2 | big-endian | size | 0.90 |
| `field_02` | 4 | 2 | big-endian | constant `d0f2` | 0.90 |
| `field_03` | 6 | 2 | big-endian | enumeration {33272, 37374} | 0.56 |
| `field_04` | 8 | 1 | big-endian | constant `8b` | 0.90 |
| `field_05` | 9 | 1 | big-endian | enumeration {229, 255} | 0.80 |
| `field_06` | 10 | 1 | big-endian | enumeration {145, 154} | 0.90 |
| `field_07` | 11 | 21 | big-endian | unknown | 0.60 |
| `field_08` | 82 | 1 | big-endian | enumeration {134, 145, 162, 163, 172, 173, 187, 197, 198, 215, 235, 246} | 0.70 |

Examples from the evidence:

```text
#0: 00 00 00 1d d0 f2 81 f8 8b ff 9a f7 d5 ef 94 b6 d1 b4 c0 9f ec 95 e6 8f e1 87 e8 ca f0 8b f6 8b f6
#2: 00 00 00 1d d0 f2 81 f8 8b ff 9a f7 d5 ef 94 b6 d1 b4 c0 9f ec 95 e6 8f e1 87 e8 ca f0 8b f6 8b f6
#4: 00 00 00 1d d0 f2 81 f8 8b ff 9a f7 d5 ef 94 b6 d1 b4 c0 9f ec 95 e6 8f e1 87 e8 ca f0 8b f6 8b f6
```

## Message type `to_device.op_0x80`

- Direction: client to device
- Role: request
- Opcode: offset 10, width 1, big-endian, mask 0xf0, value 0x80
- Answered by: `from_device.op_0x80`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 2 | big-endian | constant `0000` | 0.89 |
| `field_01` | 2 | 2 | big-endian | size | 0.89 |
| `field_02` | 4 | 2 | big-endian | constant `d0f2` | 0.89 |
| `field_03` | 6 | 4 | big-endian | enumeration {2179107567, 2549784555} | 0.55 |
| `field_04` | 10 | 1 | big-endian | enumeration {139, 142} | 0.88 |
| `field_05` | 11 | 21 | big-endian | unknown | 0.59 |
| `field_06` | 219 | 1 | big-endian | unknown | 0.79 |

### Selectors

| Source | Echoed | Distinct values | Coverage | Confidence |
|---|---|---|---|---|
| field field_05 | no | 8 | 1.00 | 0.93 |

Examples from the evidence:

```text
#24: 00 00 00 1d d0 f2 81 e2 8a ef 8b fe 92 f7 d5 ef 94 b6 d1 b4 c0 9f ed 98 f4 91 e2 c0 fa 81 fc 81 fc
#26: 00 00 00 af d0 f2 81 e2 8a ef 8b fe 92 f7 d5 ef 94 b6 d7 b3 d7 88 fa 8f e3 86 a4 9e e5 c7 b4 d5 b6 c2 e0 da eb c7 e5 8b ea 87 e2 c0 fa d8 bb da ... (179 bytes)
#28: 00 00 00 1d d0 f2 81 e2 8a ef 8b fe 92 f7 d5 ef 94 b6 d1 b4 c0 9f ed 98 f4 91 e2 c0 fa 81 fc 81 fc
```

## Message type `to_device.op_0xc0`

- Direction: client to device
- Role: request
- Opcode: offset 10, width 1, big-endian, mask 0xf0, value 0xc0
- Answered by: `from_device.op_0xc0`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 2 | big-endian | constant `0000` | 0.54 |
| `field_01` | 2 | 2 | big-endian | size | 0.42 |
| `field_02` | 4 | 6 | big-endian | constant `d0f286ef82e7` | 0.43 |
| `field_03` | 10 | 1 | big-endian | constant `c5` | 0.54 |
| `field_04` | 11 | 11 | big-endian | constant `ff84a6c1a4d08ffb92ff9a` | 0.43 |
| `field_05` | 22 | 3 | big-endian | unknown | 0.27 |
| `field_06` | 25 | 1 | big-endian | constant `84` | 0.54 |
| `field_07` | 26 | 1 | big-endian | constant `a6` | 0.36 |
| `field_08` | 30 | 2 | big-endian | unknown | 0.34 |

Examples from the evidence:

```text
#50: 00 00 00 18 d0 f2 86 ef 82 e7 c5 ff 84 a6 c1 a4 d0 8f fb 92 ff 9a b8 82 f9 84 f9 84
#52: 00 00 00 1c d0 f2 86 ef 82 e7 c5 ff 84 a6 c1 a4 d0 8f fb 92 ff 9a e0 8f e1 84 a6 9c e7 9a e7 9a
#118: 00 00 00 1c d0 f2 86 ef 82 e7 c5 ff 84 a6 c1 a4 d0 8f fb 92 ff 9a e0 8f e1 84 a6 9c e7 9a e7 9a
```

## Message type `to_device.op_0xa0`

- Direction: client to device
- Role: request
- Opcode: offset 10, width 1, big-endian, mask 0xf0, value 0xa0
- Answered by: `from_device.op_0xa0`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 2 | big-endian | constant `0000` | 0.33 |
| `field_01` | 2 | 2 | big-endian | constant `001f` | 0.33 |
| `field_02` | 4 | 6 | big-endian | constant `d0f29cf3acdf` | 0.27 |
| `field_03` | 10 | 1 | big-endian | constant `aa` | 0.33 |
| `field_04` | 11 | 24 | big-endian | constant `c9a1fe93fc98ed81e4c6fc87a5c2a7d38cf4d6ec97ea97ea` | 0.27 |

Examples from the evidence:

```text
#56: 00 00 00 1f d0 f2 9c f3 ac df aa c9 a1 fe 93 fc 98 ed 81 e4 c6 fc 87 a5 c2 a7 d3 8c f4 d6 ec 97 ea 97 ea
#64: 00 00 00 1f d0 f2 9c f3 ac df aa c9 a1 fe 93 fc 98 ed 81 e4 c6 fc 87 a5 c2 a7 d3 8c f4 d6 ec 97 ea 97 ea
```

## Message type `from_device.op_0x90`

- Direction: device to client
- Role: response
- Opcode: offset 10, width 1, big-endian, mask 0xf0, value 0x90
- Responds to: `to_device.op_0x90`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 2 | big-endian | constant `0000` | 0.90 |
| `field_01` | 2 | 2 | big-endian | size | 0.90 |
| `field_02` | 4 | 2 | big-endian | constant `d0f2` | 0.90 |
| `field_03` | 6 | 2 | big-endian | echo | 0.56 |
| `field_04` | 8 | 1 | big-endian | constant `8b` | 0.90 |
| `field_05` | 9 | 1 | big-endian | echo | 0.80 |
| `field_06` | 10 | 1 | big-endian | echo | 0.90 |
| `field_07` | 11 | 27 | big-endian | unknown | 0.60 |
| `field_08` | 265 | 2 | big-endian | enumeration {35061, 35830, 36279, 38376, 40675, 50875, 54441, 56456, 56713, 59796} | 0.56 |

Examples from the evidence:

```text
#1: 00 00 02 52 d0 f2 81 f8 8b ff 9a f7 d5 ef 94 b6 d1 b4 c0 9f ec 95 e6 8f e1 87 e8 ca f0 8b a9 da ad f2 84 e1 93 b1 8b a9 98 b6 86 a8 90 b0 f2 87 ... (598 bytes)
#3: 00 00 02 52 d0 f2 81 f8 8b ff 9a f7 d5 ef 94 b6 d1 b4 c0 9f ec 95 e6 8f e1 87 e8 ca f0 8b a9 da ad f2 84 e1 93 b1 8b a9 98 b6 86 a8 90 b0 f2 87 ... (598 bytes)
#5: 00 00 02 52 d0 f2 81 f8 8b ff 9a f7 d5 ef 94 b6 d1 b4 c0 9f ec 95 e6 8f e1 87 e8 ca f0 8b a9 da ad f2 84 e1 93 b1 8b a9 98 b6 86 a8 90 b0 f2 87 ... (598 bytes)
```

## Message type `from_device.op_0x80`

- Direction: device to client
- Role: response
- Opcode: offset 10, width 1, big-endian, mask 0xf0, value 0x80
- Responds to: `to_device.op_0x80`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 2 | big-endian | constant `0000` | 0.89 |
| `field_01` | 2 | 2 | big-endian | size | 0.89 |
| `field_02` | 4 | 2 | big-endian | constant `d0f2` | 0.89 |
| `field_03` | 6 | 4 | big-endian | echo | 0.55 |
| `field_04` | 10 | 1 | big-endian | echo | 0.89 |
| `field_05` | 11 | 34 | big-endian | unknown | 0.59 |

Examples from the evidence:

```text
#25: 00 00 00 43 d0 f2 81 e2 8a ef 8b fe 92 f7 d5 ef 94 b6 d1 b4 c0 9f ed 98 f4 91 e2 c0 fa 81 a3 c6 a8 c9 ab c7 a2 80 ba 8b a7 85 f7 82 ee 8b d4 b8 ... (71 bytes)
#27: 00 00 00 50 d0 f2 81 e2 8a ef 8b fe 92 f7 d5 ef 94 b6 d7 b3 d7 88 fa 8f e3 86 a4 9e e5 c7 ae ca e8 d2 f0 b1 86 b1 f2 cb f3 c0 f1 b5 83 b7 84 c0 ... (84 bytes)
#29: 00 00 01 00 d0 f2 81 e2 8a ef 8b fe 92 f7 d5 ef 94 b6 d1 b4 c0 9f ed 98 f4 91 e2 c0 fa 81 a3 c6 a8 c9 ab c7 a2 80 ba 8b a7 85 f7 82 ee 8b d4 b8 ... (260 bytes)
```

## Message type `from_device.op_0xc0`

- Direction: device to client
- Role: response
- Opcode: offset 10, width 1, big-endian, mask 0xf0, value 0xc0
- Responds to: `to_device.op_0xc0`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 2 | big-endian | constant `0000` | 0.54 |
| `field_01` | 2 | 2 | big-endian | size | 0.42 |
| `field_02` | 4 | 6 | big-endian | constant `d0f286ef82e7` | 0.43 |
| `field_03` | 10 | 1 | big-endian | constant `c5` | 0.54 |
| `field_04` | 11 | 11 | big-endian | constant `ff84a6c1a4d08ffb92ff9a` | 0.43 |
| `field_05` | 22 | 1 | big-endian | constant `e0` | 0.36 |
| `field_06` | 26 | 6 | big-endian | unknown | 0.27 |
| `field_07` | 32 | 1 | big-endian | constant `a6` | 0.54 |
| `field_08` | 33 | 1 | big-endian | constant `c3` | 0.36 |
| `field_09` | 36 | 9 | big-endian | unknown | 0.27 |
| `field_10` | 45 | 1 | big-endian | constant `a9` | 0.54 |
| `field_11` | 46 | 1 | big-endian | constant `dd` | 0.36 |
| `field_12` | 64 | 3 | big-endian | unknown | 0.27 |
| `field_13` | 67 | 1 | big-endian | constant `b4` | 0.54 |
| `field_14` | 68 | 20 | big-endian | unknown | 0.27 |
| `field_15` | 88 | 1 | big-endian | constant `87` | 0.54 |
| `field_16` | 89 | 1 | big-endian | constant `a1` | 0.36 |
| `field_17` | 90 | 5 | big-endian | unknown | 0.27 |
| `field_18` | 95 | 1 | big-endian | constant `c8` | 0.54 |
| `field_19` | 96 | 1 | big-endian | constant `a9` | 0.36 |
| `field_20` | 100 | 2 | big-endian | unknown | 0.34 |
| `field_21` | 102 | 1 | big-endian | constant `a2` | 0.54 |
| `field_22` | 103 | 1 | big-endian | constant `fd` | 0.36 |
| `field_23` | 112 | 2 | big-endian | unknown | 0.34 |
| `field_24` | 114 | 1 | big-endian | constant `8d` | 0.54 |
| `field_25` | 115 | 1 | big-endian | constant `c9` | 0.36 |
| `field_26` | 121 | 12 | big-endian | unknown | 0.27 |
| `field_27` | 133 | 2 | big-endian | constant `a381` | 0.54 |
| `field_28` | 135 | 1 | big-endian | constant `e5` | 0.36 |
| `field_29` | 136 | 4 | big-endian | unknown | 0.34 |
| `field_30` | 140 | 1 | big-endian | constant `b4` | 0.54 |
| `field_31` | 141 | 1 | big-endian | constant `d2` | 0.36 |
| `field_32` | 144 | 5 | big-endian | unknown | 0.27 |
| `field_33` | 149 | 1 | big-endian | constant `82` | 0.54 |
| `field_34` | 150 | 1 | big-endian | constant `a0` | 0.36 |
| `field_35` | 157 | 8 | big-endian | unknown | 0.34 |

Examples from the evidence:

```text
#51: 00 00 00 69 d0 f2 86 ef 82 e7 c5 ff 84 a6 c1 a4 d0 8f fb 92 ff 9a b8 82 f9 db a2 c7 a6 d4 f6 cc fe ce fc ca e6 c4 a9 c6 a8 dc b4 96 ac 9d af 83 ... (109 bytes)
#53: 00 00 00 a1 d0 f2 86 ef 82 e7 c5 ff 84 a6 c1 a4 d0 8f fb 92 ff 9a e0 8f e1 84 a6 9c e7 c5 ac c2 a6 c3 bb 99 a3 95 b9 9b e1 8e e0 85 da a9 dd af ... (165 bytes)
#119: 00 00 00 a1 d0 f2 86 ef 82 e7 c5 ff 84 a6 c1 a4 d0 8f fb 92 ff 9a e0 8f e1 84 a6 9c e7 c5 ac c2 a6 c3 bb 99 a3 95 b9 9b e1 8e e0 85 da a9 dd af ... (165 bytes)
```

## Message type `from_device.op_0xa0`

- Direction: device to client
- Role: response
- Opcode: offset 10, width 1, big-endian, mask 0xf0, value 0xa0
- Responds to: `to_device.op_0xa0`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 2 | big-endian | constant `0000` | 0.33 |
| `field_01` | 2 | 2 | big-endian | constant `0041` | 0.33 |
| `field_02` | 4 | 6 | big-endian | constant `d0f29cf3acdf` | 0.27 |
| `field_03` | 10 | 1 | big-endian | constant `aa` | 0.33 |
| `field_04` | 11 | 58 | big-endian | constant `c9a1fe93fc98ed81e4c6fc87a5c0b2c09ffc93f792b08aa796ba98fd8ffda2cfbcdbf9c3e18ce387f29efbdbb5daae8efd88f888e795e1c3bec3` | 0.27 |

Examples from the evidence:

```text
#57: 00 00 00 41 d0 f2 9c f3 ac df aa c9 a1 fe 93 fc 98 ed 81 e4 c6 fc 87 a5 c0 b2 c0 9f fc 93 f7 92 b0 8a a7 96 ba 98 fd 8f fd a2 cf bc db f9 c3 e1 ... (69 bytes)
#65: 00 00 00 41 d0 f2 9c f3 ac df aa c9 a1 fe 93 fc 98 ed 81 e4 c6 fc 87 a5 c0 b2 c0 9f fc 93 f7 92 b0 8a a7 96 ba 98 fd 8f fd a2 cf bc db f9 c3 e1 ... (69 bytes)
```

## Warnings

- High entropy: message #1 bytes 0..598 (6.85 bits per byte), likely encrypted or compressed.
- High entropy: message #3 bytes 0..598 (6.85 bits per byte), likely encrypted or compressed.
- High entropy: message #5 bytes 0..598 (6.85 bits per byte), likely encrypted or compressed.
- High entropy: message #9 bytes 0..598 (6.84 bits per byte), likely encrypted or compressed.
- High entropy: message #13 bytes 0..598 (6.85 bits per byte), likely encrypted or compressed.
- High entropy: message #29 bytes 0..260 (6.51 bits per byte), likely encrypted or compressed.
- High entropy: message #47 bytes 0..1512 (6.80 bits per byte), likely encrypted or compressed.
- High entropy: message #49 bytes 0..544 (6.86 bits per byte), likely encrypted or compressed.
- High entropy: message #63 bytes 0..598 (6.89 bits per byte), likely encrypted or compressed.
- High entropy: message #67 bytes 0..598 (6.89 bits per byte), likely encrypted or compressed.
- High entropy: message #73 bytes 0..596 (6.85 bits per byte), likely encrypted or compressed.
- High entropy: message #77 bytes 0..596 (6.88 bits per byte), likely encrypted or compressed.
- High entropy: message #93 bytes 0..260 (6.60 bits per byte), likely encrypted or compressed.
- High entropy: message #109 bytes 0..596 (6.85 bits per byte), likely encrypted or compressed.
- High entropy: message #115 bytes 0..598 (6.89 bits per byte), likely encrypted or compressed.
- High entropy: message #117 bytes 0..544 (6.86 bits per byte), likely encrypted or compressed.
- High entropy: message #121 bytes 0..1512 (6.80 bits per byte), likely encrypted or compressed.
- High entropy: message #127 bytes 0..598 (6.89 bits per byte), likely encrypted or compressed.
- Low confidence: `to_device.op_0x90.field_03` has confidence 0.56 (below 0.70).
- Low confidence: `to_device.op_0x90.field_07` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.op_0x90.field_08` has confidence 0.70 (below 0.70).
- Low confidence: `to_device.op_0x80.field_03` has confidence 0.55 (below 0.70).
- Low confidence: `to_device.op_0x80.field_05` has confidence 0.59 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_01` has confidence 0.42 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_02` has confidence 0.43 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_03` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_04` has confidence 0.43 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_05` has confidence 0.27 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_06` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_07` has confidence 0.36 (below 0.70).
- Low confidence: `to_device.op_0xc0.field_08` has confidence 0.34 (below 0.70).
- Low confidence: `to_device.op_0xa0.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.op_0xa0.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.op_0xa0.field_02` has confidence 0.27 (below 0.70).
- Low confidence: `to_device.op_0xa0.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.op_0xa0.field_04` has confidence 0.27 (below 0.70).
- Low confidence: `from_device.op_0x90.field_03` has confidence 0.56 (below 0.70).
- Low confidence: `from_device.op_0x90.field_07` has confidence 0.60 (below 0.70).
- Low confidence: `from_device.op_0x90.field_08` has confidence 0.56 (below 0.70).
- Low confidence: `from_device.op_0x80.field_03` has confidence 0.55 (below 0.70).
- Low confidence: `from_device.op_0x80.field_05` has confidence 0.59 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_01` has confidence 0.42 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_02` has confidence 0.43 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_03` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_04` has confidence 0.43 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_05` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_06` has confidence 0.27 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_07` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_08` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_09` has confidence 0.27 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_10` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_11` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_12` has confidence 0.27 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_13` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_14` has confidence 0.27 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_15` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_16` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_17` has confidence 0.27 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_18` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_19` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_20` has confidence 0.34 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_21` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_22` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_23` has confidence 0.34 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_24` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_25` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_26` has confidence 0.27 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_27` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_28` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_29` has confidence 0.34 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_30` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_31` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_32` has confidence 0.27 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_33` has confidence 0.54 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_34` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.op_0xc0.field_35` has confidence 0.34 (below 0.70).
- Low confidence: `from_device.op_0xa0.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `from_device.op_0xa0.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `from_device.op_0xa0.field_02` has confidence 0.27 (below 0.70).
- Low confidence: `from_device.op_0xa0.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `from_device.op_0xa0.field_04` has confidence 0.27 (below 0.70).
- Unexplained fields: `to_device.op_0x90` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.op_0x80` has 2 field(s) of class `unknown`.
- Unexplained fields: `to_device.op_0xc0` has 2 field(s) of class `unknown`.
- Unexplained fields: `from_device.op_0x90` has 1 field(s) of class `unknown`.
- Unexplained fields: `from_device.op_0x80` has 1 field(s) of class `unknown`.
- Unexplained fields: `from_device.op_0xc0` has 11 field(s) of class `unknown`.
- Unexplained messages: 86 not covered by any type (#0, #2, #4, #6, #7, #8, #10, #11, #12, #14, #15, #16, #17, #18, #19, #20, #21, #22, #23, #24, #26, #28, #32, #34, #36, #37, #38, #39, #41, #42, #43, #44, #46, #48, #50, #51, #54, #55, #58, #59, #60, #61, #62, #66, #68, #69, #70, #71, #72, #74, #75, #76, #78, #79, #80, #81, #82, #83, #84, #85, #86, #87, #88, #90, #92, #96, #98, #100, #101, #102, #103, #105, #106, #107, #108, #110, #111, #112, #114, #116, #120, #122, #123, #124, #125, #126).
