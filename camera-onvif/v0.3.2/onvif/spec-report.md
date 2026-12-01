# Protocol report: `target-02`

## Overview

| | |
|---|---|
| Transport | TCP |
| Port | 22581 |
| Framing | header block ending at an empty line, body sized by the `Content-Length` header |
| Device role | server (the client connects to the device) |
| Message types | 6 (4 requests, 2 responses) |

## Expected fidelity

No response carries a fidelity record yet, so no level is claimed.

## Conversation states

8 states and 11 transitions from 70 session(s), k = 2, confidence 1.00. The initial state is `s0`.

```mermaid
flowchart LR
    start(( )) --> n_s0
    n_s0(["s0"])
    n_s1(["s1"])
    n_s2(["s2"])
    n_s3(["s3"])
    n_s4(["s4"])
    n_s5(("s5 (end x58)"))
    n_s6(("s6 (end x10)"))
    n_s7(("s7 (end x2)"))
    n_s0 -->|"→ to_device.key_/onvif/device_service x42"| n_s1
    n_s0 -->|"→ to_device.key_/onvif/media_service x22"| n_s2
    n_s0 -->|"→ to_device.key_/onvif/ptz_service x4"| n_s3
    n_s0 -->|"→ to_device.key_/onvif/imaging_service x2"| n_s4
    n_s1 -->|"← from_device.key_200 x38 [closing]"| n_s5
    n_s1 -->|"← from_device.key_400 x4 [closing]"| n_s5
    n_s2 -->|"← from_device.key_200 x22"| n_s6
    n_s3 -->|"← from_device.key_200 x4"| n_s7
    n_s4 -->|"← from_device.key_200 x16 [closing]"| n_s5
    n_s6 -->|"→ to_device.key_/onvif/media_service x12"| n_s4
    n_s7 -->|"→ to_device.key_/onvif/ptz_service x2"| n_s4
```

## Message type `to_device.key_/onvif/device_service`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_400`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 34 | big-endian | constant `504f5354202f6f6e7669662f6465766963655f7365727669636520485454502f312e` | 0.72 |
| `field_01` | 34 | 2 | big-endian | string (ascii) | 0.60 |
| `field_02` | 36 | 35 | big-endian | masked (ip) | 0.72 |
| `field_03` | 71 | 1 | big-endian | string (ascii) | 0.60 |
| `field_04` | 88 | 1 | big-endian | enumeration {80, 112} | 0.80 |
| `field_05` | 89 | 6 | big-endian | constant `7974686f6e2d` | 0.72 |
| `field_06` | 95 | 16 | big-endian | string (ascii) | 0.45 |
| `field_07` | 111 | 1 | big-endian | constant `74` | 0.90 |
| `field_08` | 112 | 1 | big-endian | constant `2d` | 0.60 |
| `field_09` | 113 | 1 | big-endian | enumeration {69, 101} | 0.80 |
| `field_10` | 114 | 1 | big-endian | constant `6e` | 0.90 |
| `field_11` | 115 | 6 | big-endian | string (ascii) | 0.45 |
| `field_12` | 121 | 2 | big-endian | constant `3a20` | 0.90 |
| `field_13` | 123 | 2 | big-endian | string (ascii) | 0.60 |
| `field_14` | 129 | 4 | big-endian | string (ascii) | 0.56 |
| `field_15` | 133 | 2 | big-endian | constant `6174` | 0.90 |
| `field_16` | 135 | 4 | big-endian | string (ascii) | 0.56 |
| `field_17` | 139 | 1 | big-endian | constant `73` | 0.90 |
| `field_18` | 140 | 1 | big-endian | constant `74` | 0.60 |
| `field_19` | 146 | 2 | big-endian | enumeration {25445, 28513} | 0.56 |
| `field_20` | 148 | 1 | big-endian | constant `70` | 0.90 |
| `field_21` | 149 | 1 | big-endian | constant `74` | 0.60 |
| `field_22` | 151 | 4 | big-endian | string (ascii) | 0.56 |
| `field_23` | 155 | 14 | big-endian | constant `0d0a436f6e6e656374696f6e3a20` | 0.72 |
| `field_24` | 169 | 1 | big-endian | constant `6b` | 0.60 |
| `field_25` | 174 | 1 | big-endian | enumeration {97, 99} | 0.80 |
| `field_26` | 175 | 1 | big-endian | constant `6c` | 0.90 |
| `field_27` | 176 | 2 | big-endian | enumeration {26998, 28531} | 0.56 |
| `field_28` | 178 | 3 | big-endian | constant `650d0a` | 0.72 |
| `field_29` | 181 | 1 | big-endian | constant `53` | 0.60 |
| `field_30` | 185 | 7 | big-endian | string (ascii) | 0.45 |
| `field_31` | 192 | 1 | big-endian | constant `20` | 0.90 |
| `field_32` | 193 | 1 | big-endian | constant `22` | 0.60 |
| `field_33` | 194 | 10 | big-endian | string (ascii) | 0.45 |
| `field_34` | 204 | 1 | big-endian | constant `2e` | 0.90 |
| `field_35` | 205 | 1 | big-endian | constant `6f` | 0.60 |
| `field_36` | 206 | 9 | big-endian | string (ascii) | 0.45 |
| `field_37` | 215 | 2 | big-endian | constant `7665` | 0.90 |
| `field_38` | 217 | 1 | big-endian | constant `72` | 0.60 |
| `field_39` | 219 | 3 | big-endian | string (ascii) | 0.45 |
| `field_40` | 222 | 1 | big-endian | constant `65` | 0.90 |
| `field_41` | 223 | 1 | big-endian | constant `76` | 0.60 |
| `field_42` | 224 | 5 | big-endian | string (ascii) | 0.45 |
| `field_43` | 229 | 1 | big-endian | constant `73` | 0.90 |
| `field_44` | 230 | 5 | big-endian | string (ascii) | 0.45 |
| `field_45` | 235 | 1 | big-endian | constant `74` | 0.90 |
| `field_46` | 236 | 5 | big-endian | string (ascii) | 0.60 |
| `field_47` | 245 | 8 | little-endian | string (ascii) | 0.80 |
| `field_48` | 253 | 2 | big-endian | string (ascii) | 0.60 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/media_service`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 230 | big-endian | masked (ip) | 0.72 |
| `field_01` | 230 | 1 | big-endian | constant `2f` | 0.60 |
| `field_02` | 231 | 3 | big-endian | constant `476574` | 0.72 |
| `field_03` | 234 | 1 | big-endian | unknown | 0.60 |
| `field_04` | 235 | 7 | big-endian | string (ascii) | 0.45 |
| `field_05` | 242 | 1 | big-endian | constant `22` | 0.60 |
| `field_06` | 243 | 9 | big-endian | constant `0d0a436f6e74656e74` | 0.72 |
| `field_07` | 252 | 1 | big-endian | string (ascii) | 0.60 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/ptz_service`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 227 | big-endian | masked (ip) | 0.54 |
| `field_01` | 227 | 4 | big-endian | string (ascii) | 0.45 |
| `field_02` | 231 | 15 | big-endian | constant `220d0a436f6e74656e742d54797065` | 0.54 |
| `field_03` | 246 | 1 | big-endian | string (ascii) | 0.45 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/imaging_service`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: none

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.30 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.33 |
| `field_02` | 5 | 22 | big-endian | constant `2f6f6e7669662f696d6167696e675f73657276696365` | 0.30 |
| `field_03` | 27 | 1 | big-endian | constant `20` | 0.33 |
| `field_04` | 28 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.30 |
| `field_05` | 43 | 1 | big-endian | constant `20` | 0.33 |
| `field_06` | 44 | 28 | big-endian | masked (ip) | 0.30 |
| `field_07` | 72 | 1 | big-endian | constant `20` | 0.33 |
| `field_08` | 73 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.30 |
| `field_09` | 83 | 1 | big-endian | constant `20` | 0.33 |
| `field_10` | 84 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.30 |
| `field_11` | 123 | 1 | big-endian | constant `20` | 0.33 |
| `field_12` | 124 | 5 | big-endian | constant `677a69702c` | 0.30 |
| `field_13` | 129 | 1 | big-endian | constant `20` | 0.33 |
| `field_14` | 130 | 8 | big-endian | constant `6465666c6174652c` | 0.30 |
| `field_15` | 138 | 1 | big-endian | constant `20` | 0.33 |
| `field_16` | 139 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.30 |
| `field_17` | 152 | 1 | big-endian | constant `20` | 0.33 |
| `field_18` | 153 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.30 |
| `field_19` | 169 | 1 | big-endian | constant `20` | 0.33 |
| `field_20` | 170 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.30 |
| `field_21` | 193 | 1 | big-endian | constant `20` | 0.33 |
| `field_22` | 194 | 75 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f696d6167696e672f7773646c2f476574496d6167696e6753657474696e6773220d0a436f6e74656e742d547970653a` | 0.30 |
| `field_23` | 269 | 1 | big-endian | constant `20` | 0.33 |
| `field_24` | 270 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.30 |
| `field_25` | 291 | 1 | big-endian | constant `20` | 0.33 |
| `field_26` | 292 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.30 |
| `field_27` | 306 | 1 | big-endian | constant `20` | 0.33 |
| `field_28` | 307 | 84 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f696d6167696e672f7773646c2f476574496d6167696e6753657474696e6773220d0a436f6e74656e742d4c656e6774683a` | 0.30 |
| `field_29` | 391 | 1 | big-endian | constant `20` | 0.33 |
| `field_30` | 392 | 13 | big-endian | constant `313033340d0a0d0a3c3f786d6c` | 0.30 |
| `field_31` | 405 | 1 | big-endian | constant `20` | 0.33 |
| `field_32` | 406 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.30 |
| `field_33` | 419 | 1 | big-endian | constant `20` | 0.33 |
| `field_34` | 420 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.30 |
| `field_35` | 457 | 1 | big-endian | constant `20` | 0.33 |
| `field_36` | 458 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.30 |
| `field_37` | 546 | 1 | big-endian | constant `20` | 0.33 |
| `field_38` | 547 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.30 |
| `field_39` | 712 | 1 | big-endian | masked (credential) | 0.33 |
| `field_40` | 713 | 160 | big-endian | string (ascii) | 0.30 |
| `field_41` | 873 | 1 | big-endian | constant `20` | 0.33 |
| `field_42` | 874 | 159 | big-endian | string (ascii) | 0.30 |
| `field_43` | 1033 | 1 | big-endian | constant `20` | 0.33 |
| `field_44` | 1034 | 227 | big-endian | string (ascii) | 0.30 |
| `field_45` | 1261 | 1 | big-endian | constant `20` | 0.33 |
| `field_46` | 1262 | 172 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f696d6167696e672f7773646c223e3c6e73303a566964656f536f75726365546f6b656e3e766964656f5f736f757263655f303c2f6e73303a566964656f536f75726365546f6b656e3e3c2f6e73303a476574496d6167696e6753657474696e67733e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.30 |

Examples are withheld: this type has fields marked sensitive.

## Message type `from_device.key_200`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: unknown

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 98 | big-endian | constant `485454502f312e3120323030204f4b0d0a436f6e74656e742d547970653a206170706c69636174696f6e2f736f61702b786d6c3b20636861727365743d7574662d380d0a446174653a205475652c2030312044656320323032362031303a31373a32` | 0.72 |
| `field_01` | 98 | 1 | big-endian | volatile | 0.80 |
| `field_02` | 99 | 6 | big-endian | constant `20474d540d0a` | 0.72 |
| `field_03` | 105 | 6 | big-endian | string (ascii) | 0.60 |
| `field_04` | 111 | 4 | big-endian | string (ascii) | 0.56 |
| `field_05` | 115 | 2 | big-endian | constant `6e67` | 0.90 |
| `field_06` | 117 | 5 | big-endian | string (ascii) | 0.60 |
| `field_07` | 122 | 2 | big-endian | enumeration {3338, 12341, 12596, 12599, 12850, 13108, 13620, 13880, 14132, 14390, 14647} | 0.56 |
| `field_08` | 124 | 2 | big-endian | constant `0d0a` | 0.90 |
| `field_09` | 126 | 1 | big-endian | constant `0d` | 0.60 |
| `field_10` | 127 | 117 | big-endian | constant `0a3c3f786d6c2076657273696f6e3d22312e302220656e636f64696e673d225554462d38223f3e0a3c456e76656c6f706520786d6c6e733d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e0a20203c426f647920786d6c6e733d22687474` | 0.72 |
| `field_11` | 244 | 1 | big-endian | string (ascii) | 0.60 |

Examples from the evidence:

```text
#1: 48 54 54 50 2f 31 2e 31 20 32 30 30 20 4f 4b 0d 0a 43 6f 6e 74 65 6e 74 2d 54 79 70 65 3a 20 61 70 70 6c 69 63 61 74 69 6f 6e 2f 73 6f 61 70 2b ... (1497 bytes)
#21: 48 54 54 50 2f 31 2e 31 20 32 30 30 20 4f 4b 0d 0a 43 6f 6e 74 65 6e 74 2d 54 79 70 65 3a 20 61 70 70 6c 69 63 61 74 69 6f 6e 2f 73 6f 61 70 2b ... (1497 bytes)
#41: 48 54 54 50 2f 31 2e 31 20 32 30 30 20 4f 4b 0d 0a 43 6f 6e 74 65 6e 74 2d 54 79 70 65 3a 20 61 70 70 6c 69 63 61 74 69 6f 6e 2f 73 6f 61 70 2b ... (633 bytes)
```

## Message type `from_device.key_400`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: `to_device.key_/onvif/device_service`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 107 | big-endian | constant `485454502f312e31203430302042616420526571756573740d0a436f6e74656e742d547970653a206170706c69636174696f6e2f736f61702b786d6c3b20636861727365743d7574662d380d0a446174653a205475652c2030312044656320323032362031303a31373a32` | 0.43 |
| `field_01` | 107 | 1 | big-endian | unknown | 0.48 |
| `field_02` | 108 | 25 | big-endian | constant `20474d540d0a436f6e74656e742d4c656e6774683a20343332` | 0.43 |
| `field_03` | 133 | 1 | big-endian | constant `0d` | 0.36 |
| `field_04` | 134 | 101 | big-endian | constant `0a0d0a3c3f786d6c2076657273696f6e3d22312e302220656e636f64696e673d225554462d38223f3e0a3c456e76656c6f706520786d6c6e733d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e0a` | 0.43 |
| `field_05` | 235 | 2 | big-endian | constant `2020` | 0.36 |

Examples from the evidence:

```text
#81: 48 54 54 50 2f 31 2e 31 20 34 30 30 20 42 61 64 20 52 65 71 75 65 73 74 0d 0a 43 6f 6e 74 65 6e 74 2d 54 79 70 65 3a 20 61 70 70 6c 69 63 61 74 ... (569 bytes)
#83: 48 54 54 50 2f 31 2e 31 20 34 30 30 20 42 61 64 20 52 65 71 75 65 73 74 0d 0a 43 6f 6e 74 65 6e 74 2d 54 79 70 65 3a 20 61 70 70 6c 69 63 61 74 ... (588 bytes)
#85: 48 54 54 50 2f 31 2e 31 20 34 30 30 20 42 61 64 20 52 65 71 75 65 73 74 0d 0a 43 6f 6e 74 65 6e 74 2d 54 79 70 65 3a 20 61 70 70 6c 69 63 61 74 ... (588 bytes)
```

## Warnings

- Low confidence: `to_device.key_/onvif/device_service.field_01` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_03` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_06` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_08` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_11` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_13` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_14` has confidence 0.56 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_16` has confidence 0.56 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_18` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_19` has confidence 0.56 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_21` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_22` has confidence 0.56 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_24` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_27` has confidence 0.56 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_29` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_30` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_32` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_33` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_35` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_36` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_38` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_39` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_41` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_42` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_44` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_46` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service.field_48` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service.field_01` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service.field_03` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service.field_04` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service.field_05` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service.field_07` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service.field_00` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service.field_01` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service.field_02` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service.field_03` has confidence 0.45 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_00` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_02` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_04` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_05` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_06` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_07` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_08` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_09` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_10` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_11` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_12` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_13` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_14` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_15` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_16` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_17` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_18` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_19` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_20` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_21` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_22` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_23` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_24` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_25` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_26` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_27` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_28` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_29` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_30` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_31` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_32` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_33` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_34` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_35` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_36` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_37` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_38` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_39` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_40` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_41` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_42` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_43` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_44` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_45` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/imaging_service.field_46` has confidence 0.30 (below 0.70).
- Low confidence: `from_device.key_200.field_03` has confidence 0.60 (below 0.70).
- Low confidence: `from_device.key_200.field_04` has confidence 0.56 (below 0.70).
- Low confidence: `from_device.key_200.field_06` has confidence 0.60 (below 0.70).
- Low confidence: `from_device.key_200.field_07` has confidence 0.56 (below 0.70).
- Low confidence: `from_device.key_200.field_09` has confidence 0.60 (below 0.70).
- Low confidence: `from_device.key_200.field_11` has confidence 0.60 (below 0.70).
- Low confidence: `from_device.key_400.field_00` has confidence 0.43 (below 0.70).
- Low confidence: `from_device.key_400.field_01` has confidence 0.48 (below 0.70).
- Low confidence: `from_device.key_400.field_02` has confidence 0.43 (below 0.70).
- Low confidence: `from_device.key_400.field_03` has confidence 0.36 (below 0.70).
- Low confidence: `from_device.key_400.field_04` has confidence 0.43 (below 0.70).
- Low confidence: `from_device.key_400.field_05` has confidence 0.36 (below 0.70).
- Unexplained fields: `to_device.key_/onvif/media_service` has 1 field(s) of class `unknown`.
- Unexplained fields: `from_device.key_400` has 1 field(s) of class `unknown`.
- Unexplained messages: 80 not covered by any type (#1, #5, #7, #9, #11, #13, #15, #17, #19, #21, #22, #25, #27, #28, #31, #33, #34, #37, #39, #40, #43, #45, #46, #49, #51, #52, #55, #57, #58, #61, #63, #64, #67, #69, #70, #75, #76, #79, #82, #83, #84, #85, #87, #88, #91, #93, #94, #97, #98, #101, #103, #105, #106, #109, #111, #112, #115, #117, #118, #121, #123, #124, #127, #129, #131, #133, #134, #137, #141, #143, #147, #149, #150, #153, #155, #157, #159, #161, #163, #164).
