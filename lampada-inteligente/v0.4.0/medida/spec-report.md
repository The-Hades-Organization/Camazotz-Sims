# Protocol report: `target-05`

## Overview

| | |
|---|---|
| Transport | TCP |
| Port | unknown |
| Framing | delimiter 0x0d0a |
| Device role | server (the client connects to the device) |
| Message types | 13 (11 requests, 2 responses) |

## Expected fidelity

No response carries a fidelity record yet, so no level is claimed.

## Conversation states

2 states and 15 transitions from 2 session(s), k = 2, confidence 0.37. The initial state is `s0`.

- only 2 sessions support the automaton

```mermaid
flowchart LR
    start(( )) --> n_s0
    n_s0(["s0"])
    n_s1(("s1 (loop) (end x2)"))
    n_s0 -->|"→ to_device.key_get_prop x1"| n_s1
    n_s0 -->|"← from_device.key_method x1"| n_s1
    n_s1 -->|"→ to_device.key_get_prop x9 [loop]"| n_s1
    n_s1 -->|"← from_device.key_id x45 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_set_power x6 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_set_bright x6 [loop]"| n_s1
    n_s1 -->|"← from_device.key_method x55 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_set_ct_abx x4 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_set_rgb x4 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_set_hsv x2 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_set_name x4 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_toggle x2 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_start_cf x2 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_stop_cf x2 [loop]"| n_s1
    n_s1 -->|"→ to_device.key_no_such_method x2 [loop]"| n_s1
```

## Message type `to_device.key_get_prop`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.54 |
| `field_01` | 1 | 6 | big-endian | constant `7b226964223a` | 0.65 |
| `field_02` | 7 | 1 | big-endian | unknown | 0.54 |
| `field_03` | 8 | 1 | big-endian | unknown | 0.72 |
| `field_04` | 9 | 31 | big-endian | constant `2c226d6574686f64223a226765745f70726f70222c22706172616d73223a5b` | 0.65 |
| `field_05` | 40 | 6 | big-endian | string (ascii) | 0.54 |
| `field_06` | 130 | 5 | big-endian | constant `225d7d0d0a` | 0.65 |

Examples from the evidence:

```text
#0: 7b 22 69 64 22 3a 30 2c 22 6d 65 74 68 6f 64 22 3a 22 67 65 74 5f 70 72 6f 70 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 70 6f 77 65 72 22 2c 22 62 ... (133 bytes)
#1: 20 7b 22 69 64 22 3a 31 2c 22 6d 65 74 68 6f 64 22 3a 22 67 65 74 5f 70 72 6f 70 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 70 6f 77 65 72 22 5d 7d ... (50 bytes)
#2: 20 7b 22 69 64 22 3a 32 2c 22 6d 65 74 68 6f 64 22 3a 22 67 65 74 5f 70 72 6f 70 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 62 72 69 67 68 74 22 2c ... (56 bytes)
```

## Message type `to_device.key_set_power`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.67 |
| `field_01` | 1 | 61 | big-endian | string (ascii) | 0.60 |
| `field_02` | 62 | 1 | big-endian | constant `0a` | 0.67 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 4 to 37 | counter (step 11) | 0.75 |
| `$.method` | string | yes | length 9 to 9 | constant `"set_power"` | 0.75 |
| `$.params` | array | yes | length 3 to 3 | unknown | 0.00 |
| `$.params[]` | mixed | yes | 0 to 0 | enumeration {`"on"`, `"sudden"`, `0`, `"off"`, `"maybe"`} | 0.75 |

Examples from the evidence:

```text
#4: 20 7b 22 69 64 22 3a 34 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 70 6f 77 65 72 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 6f 6e 22 2c 22 73 75 ... (59 bytes)
#15: 20 7b 22 69 64 22 3a 31 35 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 70 6f 77 65 72 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 6f 66 66 22 2c 22 ... (61 bytes)
#20: 20 7b 22 69 64 22 3a 32 30 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 70 6f 77 65 72 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 6d 61 79 62 65 22 ... (63 bytes)
```

## Message type `to_device.key_set_bright`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.67 |
| `field_01` | 1 | 58 | big-endian | string (ascii) | 0.60 |
| `field_02` | 59 | 1 | big-endian | constant `0a` | 0.67 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 5 to 41 | counter (step 13) | 0.75 |
| `$.method` | string | yes | length 10 to 10 | constant `"set_bright"` | 0.75 |
| `$.params` | array | yes | length 3 to 3 | unknown | 0.00 |
| `$.params[]` | mixed | yes | 0 to 999 | enumeration {`30`, `"sudden"`, `0`, `80`, `999`} | 0.75 |

Examples from the evidence:

```text
#5: 20 7b 22 69 64 22 3a 35 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 62 72 69 67 68 74 22 2c 22 70 61 72 61 6d 73 22 3a 5b 33 30 2c 22 73 75 64 ... (58 bytes)
#6: 20 7b 22 69 64 22 3a 36 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 62 72 69 67 68 74 22 2c 22 70 61 72 61 6d 73 22 3a 5b 38 30 2c 22 73 75 64 ... (58 bytes)
#19: 20 7b 22 69 64 22 3a 31 39 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 62 72 69 67 68 74 22 2c 22 70 61 72 61 6d 73 22 3a 5b 39 39 39 2c 22 73 ... (60 bytes)
```

## Message type `to_device.key_set_ct_abx`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.54 |
| `field_01` | 1 | 59 | big-endian | string (ascii) | 0.48 |
| `field_02` | 60 | 1 | big-endian | constant `0a` | 0.54 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 7 to 30 | counter (step 1) | 0.60 |
| `$.method` | string | yes | length 10 to 10 | constant `"set_ct_abx"` | 0.60 |
| `$.params` | array | yes | length 3 to 3 | unknown | 0.00 |
| `$.params[]` | mixed | yes | 0 to 5000 | enumeration {`2700`, `"sudden"`, `0`, `5000`} | 0.60 |

Examples from the evidence:

```text
#7: 20 7b 22 69 64 22 3a 37 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 63 74 5f 61 62 78 22 2c 22 70 61 72 61 6d 73 22 3a 5b 32 37 30 30 2c 22 73 ... (60 bytes)
#8: 20 7b 22 69 64 22 3a 38 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 63 74 5f 61 62 78 22 2c 22 70 61 72 61 6d 73 22 3a 5b 35 30 30 30 2c 22 73 ... (60 bytes)
#29: 20 7b 22 69 64 22 3a 32 39 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 63 74 5f 61 62 78 22 2c 22 70 61 72 61 6d 73 22 3a 5b 32 37 30 30 2c 22 ... (61 bytes)
```

## Message type `to_device.key_set_rgb`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.54 |
| `field_01` | 1 | 60 | big-endian | string (ascii) | 0.48 |
| `field_02` | 61 | 1 | big-endian | constant `0a` | 0.54 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 9 to 32 | counter (step 1) | 0.60 |
| `$.method` | string | yes | length 7 to 7 | constant `"set_rgb"` | 0.60 |
| `$.params` | array | yes | length 3 to 3 | unknown | 0.00 |
| `$.params[]` | mixed | yes | 0 to 16711680 | enumeration {`16711680`, `"sudden"`, `0`, `33023`} | 0.60 |

Examples from the evidence:

```text
#9: 20 7b 22 69 64 22 3a 39 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 72 67 62 22 2c 22 70 61 72 61 6d 73 22 3a 5b 31 36 37 31 31 36 38 30 2c 22 ... (61 bytes)
#10: 20 7b 22 69 64 22 3a 31 30 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 72 67 62 22 2c 22 70 61 72 61 6d 73 22 3a 5b 33 33 30 32 33 2c 22 73 75 ... (59 bytes)
#31: 20 7b 22 69 64 22 3a 33 31 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 72 67 62 22 2c 22 70 61 72 61 6d 73 22 3a 5b 31 36 37 31 31 36 38 30 2c ... (62 bytes)
```

## Message type `to_device.key_set_hsv`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.33 |
| `field_01` | 1 | 58 | big-endian | string (ascii) | 0.30 |
| `field_02` | 59 | 1 | big-endian | constant `0a` | 0.33 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 11 to 33 | unknown | 0.37 |
| `$.method` | string | yes | length 7 to 7 | constant `"set_hsv"` | 0.37 |
| `$.params` | array | yes | length 4 to 4 | unknown | 0.00 |
| `$.params[]` | mixed | yes | 0 to 120 | unknown | 0.37 |

Examples from the evidence:

```text
#11: 20 7b 22 69 64 22 3a 31 31 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 68 73 76 22 2c 22 70 61 72 61 6d 73 22 3a 5b 31 32 30 2c 35 30 2c 22 73 ... (60 bytes)
#33: 20 7b 22 69 64 22 3a 33 33 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 68 73 76 22 2c 22 70 61 72 61 6d 73 22 3a 5b 31 32 30 2c 35 30 2c 22 73 ... (60 bytes)
```

## Message type `to_device.key_set_name`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.54 |
| `field_01` | 1 | 50 | big-endian | string (ascii) | 0.48 |
| `field_02` | 51 | 1 | big-endian | constant `0a` | 0.54 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 12 to 35 | counter (step 1) | 0.60 |
| `$.method` | string | yes | length 8 to 8 | constant `"set_name"` | 0.60 |
| `$.params` | array | yes | length 1 to 1 | unknown | 0.00 |
| `$.params[]` | string | yes | length 6 to 6 | unknown | 0.60 |

Examples from the evidence:

```text
#12: 20 7b 22 69 64 22 3a 31 32 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 6e 61 6d 65 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 6c 61 6d 70 2d 61 22 ... (52 bytes)
#13: 20 7b 22 69 64 22 3a 31 33 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 6e 61 6d 65 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 6c 61 6d 70 2d 62 22 ... (52 bytes)
#34: 20 7b 22 69 64 22 3a 33 34 2c 22 6d 65 74 68 6f 64 22 3a 22 73 65 74 5f 6e 61 6d 65 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 6c 61 6d 70 2d 61 22 ... (52 bytes)
```

## Message type `to_device.key_toggle`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.33 |
| `field_01` | 1 | 50 | big-endian | string (ascii) | 0.30 |
| `field_02` | 51 | 1 | big-endian | constant `0a` | 0.33 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 14 to 36 | unknown | 0.37 |
| `$.method` | string | yes | length 6 to 6 | constant `"toggle"` | 0.37 |
| `$.params` | array | yes | length 2 to 2 | unknown | 0.00 |
| `$.params[]` | mixed | yes | 0 to 0 | unknown | 0.37 |

Examples from the evidence:

```text
#14: 20 7b 22 69 64 22 3a 31 34 2c 22 6d 65 74 68 6f 64 22 3a 22 74 6f 67 67 6c 65 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 73 75 64 64 65 6e 22 2c 30 ... (52 bytes)
#36: 20 7b 22 69 64 22 3a 33 36 2c 22 6d 65 74 68 6f 64 22 3a 22 74 6f 67 67 6c 65 22 2c 22 70 61 72 61 6d 73 22 3a 5b 22 73 75 64 64 65 6e 22 2c 30 ... (52 bytes)
```

## Message type `to_device.key_start_cf`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.33 |
| `field_01` | 1 | 77 | big-endian | string (ascii) | 0.30 |
| `field_02` | 78 | 1 | big-endian | constant `0a` | 0.33 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 16 to 38 | unknown | 0.37 |
| `$.method` | string | yes | length 8 to 8 | constant `"start_cf"` | 0.37 |
| `$.params` | array | yes | length 3 to 3 | unknown | 0.00 |
| `$.params[]` | mixed | yes | 0 to 4 | unknown | 0.37 |

Examples from the evidence:

```text
#16: 20 7b 22 69 64 22 3a 31 36 2c 22 6d 65 74 68 6f 64 22 3a 22 73 74 61 72 74 5f 63 66 22 2c 22 70 61 72 61 6d 73 22 3a 5b 34 2c 30 2c 22 31 30 30 ... (79 bytes)
#38: 20 7b 22 69 64 22 3a 33 38 2c 22 6d 65 74 68 6f 64 22 3a 22 73 74 61 72 74 5f 63 66 22 2c 22 70 61 72 61 6d 73 22 3a 5b 34 2c 30 2c 22 31 30 30 ... (79 bytes)
```

## Message type `to_device.key_stop_cf`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.33 |
| `field_01` | 1 | 41 | big-endian | string (ascii) | 0.30 |
| `field_02` | 42 | 1 | big-endian | constant `0a` | 0.33 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 17 to 39 | unknown | 0.37 |
| `$.method` | string | yes | length 7 to 7 | constant `"stop_cf"` | 0.37 |
| `$.params` | array | yes | length 0 to 0 | unknown | 0.00 |

Examples from the evidence:

```text
#17: 20 7b 22 69 64 22 3a 31 37 2c 22 6d 65 74 68 6f 64 22 3a 22 73 74 6f 70 5f 63 66 22 2c 22 70 61 72 61 6d 73 22 3a 5b 5d 7d 0d 0a
#39: 20 7b 22 69 64 22 3a 33 39 2c 22 6d 65 74 68 6f 64 22 3a 22 73 74 6f 70 5f 63 66 22 2c 22 70 61 72 61 6d 73 22 3a 5b 5d 7d 0d 0a
```

## Message type `to_device.key_no_such_method`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_id`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 1 | big-endian | constant `20` | 0.33 |
| `field_01` | 1 | 48 | big-endian | string (ascii) | 0.30 |
| `field_02` | 49 | 1 | big-endian | constant `0a` | 0.33 |

### JSON body in field `field_01`

| Path | Type | Required | Range | Class | Confidence |
|---|---|---|---|---|---|
| `$` | object | yes | length 3 to 3 | unknown | 0.00 |
| `$.id` | integer | yes | 18 to 23 | unknown | 0.37 |
| `$.method` | string | yes | length 14 to 14 | constant `"no_such_method"` | 0.37 |
| `$.params` | array | yes | length 0 to 0 | unknown | 0.00 |

Examples from the evidence:

```text
#18: 20 7b 22 69 64 22 3a 31 38 2c 22 6d 65 74 68 6f 64 22 3a 22 6e 6f 5f 73 75 63 68 5f 6d 65 74 68 6f 64 22 2c 22 70 61 72 61 6d 73 22 3a 5b 5d 7d ... (50 bytes)
#23: 20 7b 22 69 64 22 3a 32 33 2c 22 6d 65 74 68 6f 64 22 3a 22 6e 6f 5f 73 75 63 68 5f 6d 65 74 68 6f 64 22 2c 22 70 61 72 61 6d 73 22 3a 5b 5d 7d ... (50 bytes)
```

## Message type `from_device.key_id`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: `to_device.key_get_prop`, `to_device.key_no_such_method`, `to_device.key_set_bright`, `to_device.key_set_ct_abx`, `to_device.key_set_hsv`, `to_device.key_set_name`, `to_device.key_set_power`, `to_device.key_set_rgb`, `to_device.key_start_cf`, `to_device.key_stop_cf`, `to_device.key_toggle`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 6 | big-endian | constant `7b226964223a` | 0.72 |
| `field_01` | 6 | 15 | big-endian | string (ascii) | 0.60 |
| `field_02` | 84 | 1 | big-endian | constant `22` | 0.90 |
| `field_03` | 85 | 1 | big-endian | enumeration {93, 125} | 0.80 |
| `field_04` | 86 | 3 | big-endian | constant `7d0d0a` | 0.72 |

Examples from the evidence:

```text
#44: 7b 22 69 64 22 3a 30 2c 22 72 65 73 75 6c 74 22 3a 5b 22 6f 66 66 22 2c 22 31 30 30 22 2c 22 34 30 30 30 22 2c 22 31 36 37 31 31 36 38 30 22 2c ... (89 bytes)
#52: 7b 22 69 64 22 3a 36 2c 22 72 65 73 75 6c 74 22 3a 5b 22 6f 6b 22 5d 7d 0d 0a
#64: 7b 22 69 64 22 3a 31 32 2c 22 72 65 73 75 6c 74 22 3a 5b 22 6f 6b 22 5d 7d 0d 0a
```

## Message type `from_device.key_method`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: unknown

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 28 | big-endian | constant `7b226d6574686f64223a2270726f7073222c22706172616d73223a7b` | 0.72 |
| `field_01` | 28 | 4 | big-endian | string (ascii) | 0.60 |
| `field_02` | 54 | 3 | big-endian | constant `223a22` | 0.72 |
| `field_03` | 57 | 1 | big-endian | string (ascii) | 0.60 |
| `field_04` | 90 | 5 | big-endian | constant `227d7d0d0a` | 0.72 |

Examples from the evidence:

```text
#49: 7b 22 6d 65 74 68 6f 64 22 3a 22 70 72 6f 70 73 22 2c 22 70 61 72 61 6d 73 22 3a 7b 22 70 6f 77 65 72 22 3a 22 6f 6e 22 7d 7d 0d 0a
#63: 7b 22 6d 65 74 68 6f 64 22 3a 22 70 72 6f 70 73 22 2c 22 70 61 72 61 6d 73 22 3a 7b 22 68 75 65 22 3a 22 31 32 30 22 2c 22 73 61 74 22 3a 22 35 ... (71 bytes)
#85: 7b 22 6d 65 74 68 6f 64 22 3a 22 70 72 6f 70 73 22 2c 22 70 61 72 61 6d 73 22 3a 7b 22 70 6f 77 65 72 22 3a 22 6f 6e 22 7d 7d 0d 0a
```

## Warnings

- Low confidence: `to_device.key_get_prop.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_get_prop.field_01` has confidence 0.65 (below 0.70).
- Low confidence: `to_device.key_get_prop.field_02` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_get_prop.field_04` has confidence 0.65 (below 0.70).
- Low confidence: `to_device.key_get_prop.field_05` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_get_prop.field_06` has confidence 0.65 (below 0.70).
- Low confidence: `to_device.key_set_power.field_00` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_set_power.field_01` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_set_power.field_02` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_set_bright.field_00` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_set_bright.field_01` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_set_bright.field_02` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_set_ct_abx.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_set_ct_abx.field_01` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_set_ct_abx.field_02` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_set_rgb.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_set_rgb.field_01` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_set_rgb.field_02` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_set_hsv.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_set_hsv.field_01` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_set_hsv.field_02` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_set_name.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_set_name.field_01` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_set_name.field_02` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_toggle.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_toggle.field_01` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_toggle.field_02` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_start_cf.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_start_cf.field_01` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_start_cf.field_02` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_stop_cf.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_stop_cf.field_01` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_stop_cf.field_02` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_no_such_method.field_00` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_no_such_method.field_01` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_no_such_method.field_02` has confidence 0.33 (below 0.70).
- Low confidence: `from_device.key_id.field_01` has confidence 0.60 (below 0.70).
- Low confidence: `from_device.key_method.field_01` has confidence 0.60 (below 0.70).
- Low confidence: `from_device.key_method.field_03` has confidence 0.60 (below 0.70).
- Unexplained fields: `to_device.key_get_prop` has 2 field(s) of class `unknown`.
- Unexplained messages: 103 not covered by any type (#0, #1, #2, #3, #22, #40, #43, #45, #46, #47, #48, #49, #50, #51, #52, #53, #54, #55, #56, #57, #58, #59, #60, #61, #62, #63, #64, #65, #66, #67, #68, #69, #70, #71, #72, #74, #75, #76, #77, #78, #79, #80, #81, #82, #83, #84, #85, #86, #87, #88, #89, #90, #91, #92, #93, #94, #95, #96, #97, #98, #99, #100, #101, #102, #103, #104, #105, #106, #107, #108, #110, #111, #112, #113, #114, #115, #116, #117, #118, #119, #120, #121, #122, #123, #124, #125, #126, #127, #128, #130, #131, #132, #133, #134, #135, #136, #137, #138, #139, #140, #141, #142, #144).
