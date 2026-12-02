# Protocol report: `target-06`

## Overview

| | |
|---|---|
| Transport | UDP |
| Port | 10161 |
| Framing | datagram (one message per UDP datagram) |
| Device role | server (the client connects to the device) |
| Message types | 9 (4 requests, 5 responses) |

## Expected fidelity

No response carries a fidelity record yet, so no level is claimed.

## Conversation states

6 states and 15 transitions from 7 session(s), k = 2, confidence 0.80. The initial state is `s0`.

```mermaid
flowchart LR
    start(( )) --> n_s0
    n_s0(["s0 (handshake)"])
    n_s1(["s1"])
    n_s2(("s2 (loop) (end x7)"))
    n_s3(["s3"])
    n_s4(["s4 (loop)"])
    n_s5(["s5"])
    n_s0 -->|"→ to_device.t01 x7 [handshake]"| n_s1
    n_s1 -->|"← from_device.t01 x1"| n_s2
    n_s1 -->|"← from_device.t04 x5"| n_s2
    n_s1 -->|"→ to_device.t04 x1"| n_s3
    n_s2 -->|"→ to_device.t01 x166 [loop]"| n_s4
    n_s2 -->|"→ to_device.t02 x1810 [loop]"| n_s4
    n_s2 -->|"→ to_device.t03 x190 [loop]"| n_s4
    n_s2 -->|"→ to_device.t04 x76 [loop]"| n_s4
    n_s3 -->|"→ to_device.t01 x1"| n_s5
    n_s4 -->|"← from_device.t01 x1967 [loop]"| n_s2
    n_s4 -->|"← from_device.t02 x86 [loop]"| n_s2
    n_s4 -->|"← from_device.t03 x142 [loop]"| n_s2
    n_s4 -->|"← from_device.t04 x41 [loop]"| n_s2
    n_s4 -->|"← from_device.t05 x6 [loop]"| n_s2
    n_s5 -->|"→ to_device.t04 x1"| n_s2
```

## Message type `to_device.t01`

- Direction: client to device
- Role: request
- Opcode: offset 0, width 1, big-endian, value 0x30
- Answered by: `from_device.t01`, `from_device.t02`, `from_device.t03`, `from_device.t04`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 48 | big-endian | unknown | 1.00 |

### Nested blocks in field `field_00`

```text
/30: block
  /30/02: constant 01, length 1 to 1, example 01
  /30/04: enumeration {70726976617465, 7075626c6963}, length 6 to 7, example 70 75 62 6c 69 63
  /30/a0: block
    /30/a0/02: unknown, length 1 to 4
    /30/a0/30: block
      /30/a0/30/30: block
        /30/a0/30/30[]/05: constant , length 0 to 0, example 
        /30/a0/30/30[]/06: identifier (base 128), length 9 to 17, example 1.3.6.1.4.1.1206.4.2.3.1.1.0
```

Examples from the evidence:

```text
#0: 30 2e 02 01 01 04 06 70 75 62 6c 69 63 a0 21 02 04 01 ec 05 1c 02 01 00 02 01 00 30 13 30 11 06 0d 2b 06 01 04 01 89 36 04 02 03 01 01 00 05 00
#22: 30 41 02 01 01 04 06 70 75 62 6c 69 63 a0 34 02 04 04 33 da b5 02 01 00 02 01 00 30 26 30 11 06 0d 2b 06 01 04 01 89 36 04 02 03 07 01 00 05 00 ... (67 bytes)
#989: 30 82 01 01 02 01 01 04 06 70 75 62 6c 69 63 a0 81 f3 02 04 03 3c b9 56 02 01 00 02 01 00 30 81 e4 30 11 06 0d 2b 06 01 04 01 89 36 04 02 03 06 ... (261 bytes)
```

## Message type `to_device.t02`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.t01`, `from_device.t02`, `from_device.t04`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 49 | big-endian | unknown | 1.00 |

### Nested blocks in field `field_00`

```text
/30: block
  /30/02: constant 01, length 1 to 1, example 01
  /30/04: constant 7075626c6963, length 6 to 6, example 70 75 62 6c 69 63
  /30/a1: block
    /30/a1/02: unknown, length 1 to 4
    /30/a1/30: block
      /30/a1/30/30: block
        /30/a1/30/30/05: constant , length 0 to 0, example 
        /30/a1/30/30/06: identifier (base 128), length 10 to 17, example 1.3.6.1.4.1.1206.4.2.3.5.8.1.3
```

Examples from the evidence:

```text
#36: 30 2f 02 01 01 04 06 70 75 62 6c 69 63 a1 22 02 04 03 d5 5a 42 02 01 00 02 01 00 30 14 30 12 06 0e 2b 06 01 04 01 89 36 04 02 03 05 08 01 03 05 ... (49 bytes)
#287: 30 30 02 01 01 04 06 70 75 62 6c 69 63 a1 23 02 04 04 34 6f 20 02 01 00 02 01 00 30 15 30 13 06 0f 2b 06 01 04 01 89 36 04 02 03 08 02 01 01 03 ... (50 bytes)
#529: 30 31 02 01 01 04 06 70 75 62 6c 69 63 a1 24 02 04 05 56 57 4e 02 01 00 02 01 00 30 16 30 14 06 10 2b 06 01 04 01 89 36 04 02 06 03 03 02 01 02 ... (51 bytes)
```

## Message type `to_device.t03`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.t02`, `from_device.t03`, `from_device.t05`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 49 | big-endian | unknown | 1.00 |

### Nested blocks in field `field_00`

```text
/30: block
  /30/02: constant 01, length 1 to 1, example 01
  /30/04: constant 7075626c6963, length 6 to 6, example 70 75 62 6c 69 63
  /30/a5: block
    /30/a5/02: unknown, length 1 to 4
    /30/a5/30: block
      /30/a5/30/30: block
        /30/a5/30/30[]/05: constant , length 0 to 0, example 
        /30/a5/30/30[]/06: identifier (base 128), length 12 to 17, example 1.3.6.1.4.1.1206.4.2.3.5.8.1.3
```

Examples from the evidence:

```text
#88: 30 2f 02 01 01 04 06 70 75 62 6c 69 63 a5 22 02 04 03 fc a4 4b 02 01 00 02 01 0a 30 14 30 12 06 0e 2b 06 01 04 01 89 36 04 02 03 05 08 01 03 05 ... (49 bytes)
#385: 30 2e 02 01 01 04 06 70 75 62 6c 69 63 a5 21 02 04 00 bf 61 6b 02 01 00 02 01 0a 30 13 30 11 06 0d 2b 06 01 04 01 89 36 04 02 03 08 02 01 05 00
#560: 30 31 02 01 01 04 06 70 75 62 6c 69 63 a5 24 02 04 05 2c 63 6d 02 01 00 02 01 0a 30 16 30 14 06 10 2b 06 01 04 01 89 36 04 02 06 03 03 02 01 02 ... (51 bytes)
```

## Message type `to_device.t04`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.t01`, `from_device.t04`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 51 | big-endian | unknown | 1.00 |

### Nested blocks in field `field_00`

```text
/30: block
  /30/02: constant 01, length 1 to 1, example 01
  /30/04: enumeration {70726976617465, 7075626c6963}, length 6 to 7, example 70 75 62 6c 69 63
  /30/a3: block
    /30/a3/02: unknown, length 1 to 4
    /30/a3/30: block
      /30/a3/30/30: block
        /30/a3/30/30[]/02: unknown, length 1 to 3
        /30/a3/30/30[]/04: unknown, length 3 to 30
        /30/a3/30/30[]/06: identifier (base 128), length 13 to 16, example 1.3.6.1.4.1.1206.4.2.3.7.6.0
```

Examples from the evidence:

```text
#979: 30 31 02 01 01 04 06 70 75 62 6c 69 63 a3 24 02 04 05 48 cc 22 02 01 00 02 01 00 30 16 30 14 06 0d 2b 06 01 04 01 89 36 04 02 03 07 06 00 02 03 ... (51 bytes)
#1968: 30 31 02 01 01 04 06 70 75 62 6c 69 63 a3 24 02 04 04 f5 f2 13 02 01 00 02 01 00 30 16 30 14 06 0d 2b 06 01 04 01 89 36 04 02 03 06 03 00 04 03 ... (51 bytes)
#3961: 30 2f 02 01 01 04 06 70 75 62 6c 69 63 a3 22 02 04 02 c5 95 ca 02 01 00 02 01 00 30 14 30 12 06 0d 2b 06 01 04 01 89 36 04 02 03 07 06 00 02 01 ... (49 bytes)
```

## Message type `from_device.t01`

- Direction: device to client
- Role: response
- Opcode: offset 0, width 1, big-endian, value 0x30
- Responds to: `to_device.t02`, `to_device.t01`, `to_device.t04`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 49 | big-endian | unknown | 1.00 |

### Nested blocks in field `field_00`

```text
/30: block
  /30/02: constant 01, length 1 to 1, example 01
  /30/04: constant 7075626c6963, length 6 to 6, example 70 75 62 6c 69 63
  /30/a2: block
    /30/a2/02: echo of /30/*/02, length 1 to 4, example 03 d5 5a 42
    /30/a2/30: block
      /30/a2/30/30: block
        /30/a2/30/30[]/02: unknown, length 1 to 4
        /30/a2/30/30[]/04: unknown, length 0 to 37
        /30/a2/30/30[]/06: identifier (base 128), length 9 to 17, example 1.3.6.1.4.1.1206.4.2.3.1.1.0
        /30/a2/30/30[]/80: constant , length 0 to 0, example 
        /30/a2/30/30[]/82: constant , length 0 to 0, example 
```

Examples from the evidence:

```text
#1970: 30 2f 02 01 01 04 06 70 75 62 6c 69 63 a2 22 02 04 01 ec 05 1c 02 01 00 02 01 00 30 14 30 12 06 0d 2b 06 01 04 01 89 36 04 02 03 01 01 00 02 01 ... (49 bytes)
#2265: 30 31 02 01 01 04 06 70 75 62 6c 69 63 a2 24 02 04 02 72 61 a3 02 01 00 02 01 00 30 16 30 14 06 0f 2b 06 01 04 01 89 36 04 02 03 08 02 01 01 0c ... (51 bytes)
#2538: 30 31 02 01 01 04 06 70 75 62 6c 69 63 a2 24 02 04 03 12 6a 36 02 01 00 02 01 00 30 16 30 14 06 0f 2b 06 01 04 01 89 36 04 02 03 0a 06 01 01 06 ... (51 bytes)
```

## Message type `from_device.t02`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: `to_device.t03`, `to_device.t01`, `to_device.t02`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 178 | big-endian | unknown | 1.00 |

### Nested blocks in field `field_00`

```text
/30: block
  /30/02: constant 01, length 1 to 1, example 01
  /30/04: constant 7075626c6963, length 6 to 6, example 70 75 62 6c 69 63
  /30/a2: block
    /30/a2/02: echo of /30/*/02, length 1 to 4, example 04 fd 80 f8
    /30/a2/30: block
      /30/a2/30/30: block
        /30/a2/30/30[]/02: unknown, length 1 to 4
        /30/a2/30/30[]/04: unknown, length 0 to 128
        /30/a2/30/30[]/06: identifier (base 128), length 13 to 17, example 1.3.6.1.4.1.1206.4.2.3.2.1.0
        /30/a2/30/30[]/82: constant , length 0 to 0
```

Examples from the evidence:

```text
#1972: 30 81 af 02 01 01 04 06 70 75 62 6c 69 63 a2 81 a1 02 04 00 8c 68 fb 02 01 00 02 01 00 30 81 92 30 12 06 0d 2b 06 01 04 01 89 36 04 02 03 02 01 ... (178 bytes)
#2002: 30 81 80 02 01 01 04 06 70 75 62 6c 69 63 a2 73 02 04 05 37 3e d8 02 01 00 02 01 00 30 65 30 12 06 0d 2b 06 01 04 01 89 36 04 02 03 09 0c 00 02 ... (131 bytes)
#2365: 30 81 eb 02 01 01 04 06 70 75 62 6c 69 63 a2 81 dd 02 04 01 a0 3e e3 02 01 00 02 01 00 30 81 ce 30 12 06 0d 2b 06 01 04 01 89 36 04 02 03 09 01 ... (238 bytes)
```

## Message type `from_device.t03`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: `to_device.t03`, `to_device.t01`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 276 | big-endian | unknown | 1.00 |

### Nested blocks in field `field_00`

```text
/30: block
  /30/02: constant 01, length 1 to 1, example 01
  /30/04: constant 7075626c6963, length 6 to 6, example 70 75 62 6c 69 63
  /30/a2: block
    /30/a2/02: echo of /30/*/02, length 1 to 4, example 03 fc a4 4b
    /30/a2/30: block
      /30/a2/30/30: block
        /30/a2/30/30[]/02: unknown, length 1 to 4
        /30/a2/30/30[]/04: unknown, length 0 to 128
        /30/a2/30/30[]/06: identifier (base 128), length 13 to 17, example 1.3.6.1.4.1.1206.4.2.3.4.1.0
```

Examples from the evidence:

```text
#1974: 30 82 01 10 02 01 01 04 06 70 75 62 6c 69 63 a2 82 01 01 02 04 05 cc d9 7d 02 01 00 02 01 00 30 81 f2 30 12 06 0d 2b 06 01 04 01 89 36 04 02 03 ... (276 bytes)
#2246: 30 82 01 03 02 01 01 04 06 70 75 62 6c 69 63 a2 81 f5 02 04 01 83 35 b2 02 01 00 02 01 00 30 81 e6 30 15 06 10 2b 06 01 04 01 89 36 04 02 03 05 ... (263 bytes)
#2524: 30 82 01 03 02 01 01 04 06 70 75 62 6c 69 63 a2 81 f5 02 04 05 de 7a 66 02 01 00 02 01 00 30 81 e6 30 15 06 10 2b 06 01 04 01 89 36 04 02 06 03 ... (263 bytes)
```

## Message type `from_device.t04`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: `to_device.t01`, `to_device.t02`, `to_device.t04`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 110 | big-endian | unknown | 1.00 |

### Nested blocks in field `field_00`

```text
/30: block
  /30/02: constant 01, length 1 to 1, example 01
  /30/04: constant 7075626c6963, length 6 to 6, example 70 75 62 6c 69 63
  /30/a2: block
    /30/a2/02: echo of /30/*/02, length 1 to 4, example 04 2e 74 8e
    /30/a2/30: block
      /30/a2/30/30: block
        /30/a2/30/30[]/02: unknown, length 1 to 3
        /30/a2/30/30[]/04: unknown, length 5 to 72
        /30/a2/30/30[]/06: identifier (base 128), length 13 to 17, example 1.3.6.1.4.1.1206.4.2.3.5.8.1.3.3.2
```

Examples from the evidence:

```text
#1980: 30 6c 02 01 01 04 06 70 75 62 6c 69 63 a2 5f 02 04 04 2e 74 8e 02 01 00 02 01 00 30 51 30 36 06 10 2b 06 01 04 01 89 36 04 02 03 05 08 01 03 03 ... (110 bytes)
#2037: 30 76 02 01 01 04 06 70 75 62 6c 69 63 a2 69 02 04 02 d0 19 5f 02 01 00 02 01 00 30 5b 30 59 06 10 2b 06 01 04 01 89 36 04 02 03 05 08 01 03 04 ... (120 bytes)
#3332: 30 6d 02 01 01 04 06 70 75 62 6c 69 63 a2 60 02 04 02 89 63 2d 02 01 00 02 01 00 30 52 30 39 06 10 2b 06 01 04 01 89 36 04 02 03 05 08 01 03 03 ... (111 bytes)
```

## Message type `from_device.t05`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: `to_device.t03`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 610 | big-endian | unknown | 0.75 |

### Nested blocks in field `field_00`

```text
/30: block
  /30/02: constant 01, length 1 to 1, example 01
  /30/04: constant 7075626c6963, length 6 to 6, example 70 75 62 6c 69 63
  /30/a2: block
    /30/a2/02: echo of /30/a5/02, length 1 to 4, example 05 66 c4 7b
    /30/a2/30: block
      /30/a2/30/30: block
        /30/a2/30/30[]/02: enumeration {00, 01, 02, 04, 4d}, length 1 to 1, example 04
        /30/a2/30/30[]/04: unknown, length 0 to 12
        /30/a2/30/30[]/06: identifier (base 128), length 13 to 16, example 1.3.6.1.4.1.1206.4.2.3.5.8.1.9.2.1
```

Examples from the evidence:

```text
#2938: 30 82 02 5e 02 01 01 04 06 70 75 62 6c 69 63 a2 82 02 4f 02 04 05 66 c4 7b 02 01 00 02 01 00 30 82 02 3f 30 15 06 10 2b 06 01 04 01 89 36 04 02 ... (610 bytes)
#2939: 30 82 02 5e 02 01 01 04 06 70 75 62 6c 69 63 a2 82 02 4f 02 04 04 34 e6 3d 02 01 00 02 01 00 30 82 02 3f 30 15 06 10 2b 06 01 04 01 89 36 04 02 ... (610 bytes)
#2940: 30 82 02 1c 02 01 01 04 06 70 75 62 6c 69 63 a2 82 02 0d 02 03 74 73 76 02 01 00 02 01 00 30 82 01 fe 30 15 06 10 2b 06 01 04 01 89 36 04 02 03 ... (544 bytes)
```

## Warnings

- High entropy: message #1993 bytes 0..315 (5.16 bits per byte), likely encrypted or compressed.
- High entropy: message #2058 bytes 0..256 (5.16 bits per byte), likely encrypted or compressed.
- High entropy: message #2252 bytes 0..256 (5.21 bits per byte), likely encrypted or compressed.
- High entropy: message #3669 bytes 0..317 (5.18 bits per byte), likely encrypted or compressed.
- High entropy: message #3919 bytes 0..256 (5.20 bits per byte), likely encrypted or compressed.
- High entropy: message #3923 bytes 0..256 (5.16 bits per byte), likely encrypted or compressed.
- Unexplained fields: `to_device.t01` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.t02` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.t03` has 1 field(s) of class `unknown`.
- Unexplained fields: `to_device.t04` has 1 field(s) of class `unknown`.
- Unexplained fields: `from_device.t01` has 1 field(s) of class `unknown`.
- Unexplained fields: `from_device.t02` has 1 field(s) of class `unknown`.
- Unexplained fields: `from_device.t03` has 1 field(s) of class `unknown`.
- Unexplained fields: `from_device.t04` has 1 field(s) of class `unknown`.
- Unexplained fields: `from_device.t05` has 1 field(s) of class `unknown`.
- Unexplained messages: 23 not covered by any type (#695, #710, #977, #978, #1469, #1478, #1917, #1962, #1963, #2944, #2945, #2947, #2948, #3668, #3929, #3930, #3932, #3933, #4199, #4219, #4280, #4483, #4484).
