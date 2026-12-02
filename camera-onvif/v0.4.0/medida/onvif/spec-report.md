# Protocol report: `target-02`

## Overview

| | |
|---|---|
| Transport | TCP |
| Port | 22581 |
| Framing | header block ending at an empty line, body sized by the `Content-Length` header |
| Device role | server (the client connects to the device) |
| Message types | 15 (13 requests, 2 responses) |

## Expected fidelity

No response carries a fidelity record yet, so no level is claimed.

## Conversation states

9 states and 19 transitions from 70 session(s), k = 2, confidence 1.00. The initial state is `s0`.

```mermaid
flowchart LR
    start(( )) --> n_s0
    n_s0(["s0"])
    n_s1(["s1"])
    n_s2(["s2"])
    n_s3(["s3"])
    n_s4(["s4"])
    n_s5(["s5"])
    n_s6(("s6 (end x64)"))
    n_s7(("s7 (end x6)"))
    n_s8(["s8"])
    n_s0 -->|"→ to_device.key_/onvif/device_service#GetCapabilities x34"| n_s1
    n_s0 -->|"→ to_device.key_/onvif/device_service#GetDeviceInformation x2"| n_s2
    n_s0 -->|"→ to_device.key_/onvif/device_service#GetServices x2"| n_s2
    n_s0 -->|"→ to_device.key_/onvif/device_service#GetSystemDateAndTime x2"| n_s2
    n_s0 -->|"→ to_device.key_/onvif/media_service#GetProfiles x18"| n_s3
    n_s0 -->|"→ to_device.key_/onvif/media_service#GetVideoSources x4"| n_s2
    n_s0 -->|"→ to_device.key_/onvif/ptz_service#GetStatus x2"| n_s2
    n_s0 -->|"→ to_device.key_/onvif/ptz_service#ContinuousMove x2"| n_s4
    n_s0 -->|"→ to_device.key_/onvif/imaging_service x2"| n_s2
    n_s0 -->|"→ to_device.key_/onvif/device_service#NoSuchMethod x2"| n_s5
    n_s1 -->|"← from_device.key_200 x32 [closing]"| n_s6
    n_s1 -->|"← from_device.key_400 x2 [closing]"| n_s6
    n_s2 -->|"← from_device.key_200 x28 [closing]"| n_s6
    n_s3 -->|"← from_device.key_200 x18"| n_s7
    n_s4 -->|"← from_device.key_200 x2"| n_s8
    n_s5 -->|"← from_device.key_400 x2 [closing]"| n_s6
    n_s7 -->|"→ to_device.key_/onvif/media_service#GetStreamUri x6"| n_s2
    n_s7 -->|"→ to_device.key_/onvif/media_service#GetSnapshotUri x6"| n_s2
    n_s8 -->|"→ to_device.key_/onvif/ptz_service#Stop x2"| n_s2
```

## Message type `to_device.key_/onvif/device_service#GetCapabilities`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`, `from_device.key_400`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.80 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.90 |
| `field_02` | 5 | 21 | big-endian | constant `2f6f6e7669662f6465766963655f73657276696365` | 0.80 |
| `field_03` | 26 | 1 | big-endian | constant `20` | 0.90 |
| `field_04` | 27 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.80 |
| `field_05` | 42 | 1 | big-endian | constant `20` | 0.90 |
| `field_06` | 43 | 28 | big-endian | masked (ip) | 0.80 |
| `field_07` | 71 | 1 | big-endian | constant `20` | 0.90 |
| `field_08` | 72 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.80 |
| `field_09` | 82 | 1 | big-endian | constant `20` | 0.90 |
| `field_10` | 83 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.80 |
| `field_11` | 122 | 1 | big-endian | constant `20` | 0.90 |
| `field_12` | 123 | 5 | big-endian | constant `677a69702c` | 0.80 |
| `field_13` | 128 | 1 | big-endian | constant `20` | 0.90 |
| `field_14` | 129 | 8 | big-endian | constant `6465666c6174652c` | 0.80 |
| `field_15` | 137 | 1 | big-endian | constant `20` | 0.90 |
| `field_16` | 138 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.80 |
| `field_17` | 151 | 1 | big-endian | constant `20` | 0.90 |
| `field_18` | 152 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.80 |
| `field_19` | 168 | 1 | big-endian | constant `20` | 0.90 |
| `field_20` | 169 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.80 |
| `field_21` | 192 | 1 | big-endian | constant `20` | 0.90 |
| `field_22` | 193 | 71 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c2f4765744361706162696c6974696573220d0a436f6e74656e742d547970653a` | 0.80 |
| `field_23` | 264 | 1 | big-endian | constant `20` | 0.90 |
| `field_24` | 265 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.80 |
| `field_25` | 286 | 1 | big-endian | constant `20` | 0.90 |
| `field_26` | 287 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.80 |
| `field_27` | 301 | 1 | big-endian | constant `20` | 0.90 |
| `field_28` | 302 | 80 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c2f4765744361706162696c6974696573220d0a436f6e74656e742d4c656e6774683a` | 0.80 |
| `field_29` | 382 | 1 | big-endian | constant `20` | 0.90 |
| `field_30` | 383 | 13 | big-endian | constant `313030300d0a0d0a3c3f786d6c` | 0.80 |
| `field_31` | 396 | 1 | big-endian | constant `20` | 0.90 |
| `field_32` | 397 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.80 |
| `field_33` | 410 | 1 | big-endian | constant `20` | 0.90 |
| `field_34` | 411 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.80 |
| `field_35` | 448 | 1 | big-endian | constant `20` | 0.90 |
| `field_36` | 449 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.80 |
| `field_37` | 537 | 1 | big-endian | constant `20` | 0.90 |
| `field_38` | 538 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.80 |
| `field_39` | 703 | 1 | big-endian | masked (credential) | 0.90 |
| `field_40` | 704 | 160 | big-endian | string (ascii) | 0.80 |
| `field_41` | 864 | 1 | big-endian | constant `20` | 0.90 |
| `field_42` | 865 | 159 | big-endian | string (ascii) | 0.80 |
| `field_43` | 1024 | 1 | big-endian | constant `20` | 0.90 |
| `field_44` | 1025 | 224 | big-endian | string (ascii) | 0.80 |
| `field_45` | 1249 | 1 | big-endian | constant `20` | 0.90 |
| `field_46` | 1250 | 141 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c223e3c6e73303a43617465676f72793e416c6c3c2f6e73303a43617465676f72793e3c2f6e73303a4765744361706162696c69746965733e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.80 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/device_service#GetDeviceInformation`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.30 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.33 |
| `field_02` | 5 | 21 | big-endian | constant `2f6f6e7669662f6465766963655f73657276696365` | 0.30 |
| `field_03` | 26 | 1 | big-endian | constant `20` | 0.33 |
| `field_04` | 27 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.30 |
| `field_05` | 42 | 1 | big-endian | constant `20` | 0.33 |
| `field_06` | 43 | 28 | big-endian | masked (ip) | 0.30 |
| `field_07` | 71 | 1 | big-endian | constant `20` | 0.33 |
| `field_08` | 72 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.30 |
| `field_09` | 82 | 1 | big-endian | constant `20` | 0.33 |
| `field_10` | 83 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.30 |
| `field_11` | 122 | 1 | big-endian | constant `20` | 0.33 |
| `field_12` | 123 | 5 | big-endian | constant `677a69702c` | 0.30 |
| `field_13` | 128 | 1 | big-endian | constant `20` | 0.33 |
| `field_14` | 129 | 8 | big-endian | constant `6465666c6174652c` | 0.30 |
| `field_15` | 137 | 1 | big-endian | constant `20` | 0.33 |
| `field_16` | 138 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.30 |
| `field_17` | 151 | 1 | big-endian | constant `20` | 0.33 |
| `field_18` | 152 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.30 |
| `field_19` | 168 | 1 | big-endian | constant `20` | 0.33 |
| `field_20` | 169 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.30 |
| `field_21` | 192 | 1 | big-endian | constant `20` | 0.33 |
| `field_22` | 193 | 76 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c2f476574446576696365496e666f726d6174696f6e220d0a436f6e74656e742d547970653a` | 0.30 |
| `field_23` | 269 | 1 | big-endian | constant `20` | 0.33 |
| `field_24` | 270 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.30 |
| `field_25` | 291 | 1 | big-endian | constant `20` | 0.33 |
| `field_26` | 292 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.30 |
| `field_27` | 306 | 1 | big-endian | constant `20` | 0.33 |
| `field_28` | 307 | 85 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c2f476574446576696365496e666f726d6174696f6e220d0a436f6e74656e742d4c656e6774683a` | 0.30 |
| `field_29` | 392 | 1 | big-endian | constant `20` | 0.33 |
| `field_30` | 393 | 12 | big-endian | constant `3935320d0a0d0a3c3f786d6c` | 0.30 |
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
| `field_44` | 1034 | 229 | big-endian | string (ascii) | 0.30 |
| `field_45` | 1263 | 1 | big-endian | constant `20` | 0.33 |
| `field_46` | 1264 | 88 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c222f3e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.30 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/device_service#GetServices`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.30 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.33 |
| `field_02` | 5 | 21 | big-endian | constant `2f6f6e7669662f6465766963655f73657276696365` | 0.30 |
| `field_03` | 26 | 1 | big-endian | constant `20` | 0.33 |
| `field_04` | 27 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.30 |
| `field_05` | 42 | 1 | big-endian | constant `20` | 0.33 |
| `field_06` | 43 | 28 | big-endian | masked (ip) | 0.30 |
| `field_07` | 71 | 1 | big-endian | constant `20` | 0.33 |
| `field_08` | 72 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.30 |
| `field_09` | 82 | 1 | big-endian | constant `20` | 0.33 |
| `field_10` | 83 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.30 |
| `field_11` | 122 | 1 | big-endian | constant `20` | 0.33 |
| `field_12` | 123 | 5 | big-endian | constant `677a69702c` | 0.30 |
| `field_13` | 128 | 1 | big-endian | constant `20` | 0.33 |
| `field_14` | 129 | 8 | big-endian | constant `6465666c6174652c` | 0.30 |
| `field_15` | 137 | 1 | big-endian | constant `20` | 0.33 |
| `field_16` | 138 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.30 |
| `field_17` | 151 | 1 | big-endian | constant `20` | 0.33 |
| `field_18` | 152 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.30 |
| `field_19` | 168 | 1 | big-endian | constant `20` | 0.33 |
| `field_20` | 169 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.30 |
| `field_21` | 192 | 1 | big-endian | constant `20` | 0.33 |
| `field_22` | 193 | 67 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c2f4765745365727669636573220d0a436f6e74656e742d547970653a` | 0.30 |
| `field_23` | 260 | 1 | big-endian | constant `20` | 0.33 |
| `field_24` | 261 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.30 |
| `field_25` | 282 | 1 | big-endian | constant `20` | 0.33 |
| `field_26` | 283 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.30 |
| `field_27` | 297 | 1 | big-endian | constant `20` | 0.33 |
| `field_28` | 298 | 76 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c2f4765745365727669636573220d0a436f6e74656e742d4c656e6774683a` | 0.30 |
| `field_29` | 374 | 1 | big-endian | constant `20` | 0.33 |
| `field_30` | 375 | 13 | big-endian | constant `313031320d0a0d0a3c3f786d6c` | 0.30 |
| `field_31` | 388 | 1 | big-endian | constant `20` | 0.33 |
| `field_32` | 389 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.30 |
| `field_33` | 402 | 1 | big-endian | constant `20` | 0.33 |
| `field_34` | 403 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.30 |
| `field_35` | 440 | 1 | big-endian | constant `20` | 0.33 |
| `field_36` | 441 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.30 |
| `field_37` | 529 | 1 | big-endian | constant `20` | 0.33 |
| `field_38` | 530 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.30 |
| `field_39` | 695 | 1 | big-endian | masked (credential) | 0.33 |
| `field_40` | 696 | 160 | big-endian | string (ascii) | 0.30 |
| `field_41` | 856 | 1 | big-endian | constant `20` | 0.33 |
| `field_42` | 857 | 159 | big-endian | string (ascii) | 0.30 |
| `field_43` | 1016 | 1 | big-endian | constant `20` | 0.33 |
| `field_44` | 1017 | 220 | big-endian | string (ascii) | 0.30 |
| `field_45` | 1237 | 1 | big-endian | constant `20` | 0.33 |
| `field_46` | 1238 | 157 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c223e3c6e73303a496e636c7564654361706162696c6974793e66616c73653c2f6e73303a496e636c7564654361706162696c6974793e3c2f6e73303a47657453657276696365733e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.30 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/device_service#GetSystemDateAndTime`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.30 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.33 |
| `field_02` | 5 | 21 | big-endian | constant `2f6f6e7669662f6465766963655f73657276696365` | 0.30 |
| `field_03` | 26 | 1 | big-endian | constant `20` | 0.33 |
| `field_04` | 27 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.30 |
| `field_05` | 42 | 1 | big-endian | constant `20` | 0.33 |
| `field_06` | 43 | 28 | big-endian | masked (ip) | 0.30 |
| `field_07` | 71 | 1 | big-endian | constant `20` | 0.33 |
| `field_08` | 72 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.30 |
| `field_09` | 82 | 1 | big-endian | constant `20` | 0.33 |
| `field_10` | 83 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.30 |
| `field_11` | 122 | 1 | big-endian | constant `20` | 0.33 |
| `field_12` | 123 | 5 | big-endian | constant `677a69702c` | 0.30 |
| `field_13` | 128 | 1 | big-endian | constant `20` | 0.33 |
| `field_14` | 129 | 8 | big-endian | constant `6465666c6174652c` | 0.30 |
| `field_15` | 137 | 1 | big-endian | constant `20` | 0.33 |
| `field_16` | 138 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.30 |
| `field_17` | 151 | 1 | big-endian | constant `20` | 0.33 |
| `field_18` | 152 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.30 |
| `field_19` | 168 | 1 | big-endian | constant `20` | 0.33 |
| `field_20` | 169 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.30 |
| `field_21` | 192 | 1 | big-endian | constant `20` | 0.33 |
| `field_22` | 193 | 76 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c2f47657453797374656d44617465416e6454696d65220d0a436f6e74656e742d547970653a` | 0.30 |
| `field_23` | 269 | 1 | big-endian | constant `20` | 0.33 |
| `field_24` | 270 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.30 |
| `field_25` | 291 | 1 | big-endian | constant `20` | 0.33 |
| `field_26` | 292 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.30 |
| `field_27` | 306 | 1 | big-endian | constant `20` | 0.33 |
| `field_28` | 307 | 85 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c2f47657453797374656d44617465416e6454696d65220d0a436f6e74656e742d4c656e6774683a` | 0.30 |
| `field_29` | 392 | 1 | big-endian | constant `20` | 0.33 |
| `field_30` | 393 | 12 | big-endian | constant `3935320d0a0d0a3c3f786d6c` | 0.30 |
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
| `field_44` | 1034 | 229 | big-endian | string (ascii) | 0.30 |
| `field_45` | 1263 | 1 | big-endian | constant `20` | 0.33 |
| `field_46` | 1264 | 88 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c222f3e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.30 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/media_service#GetProfiles`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.79 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.89 |
| `field_02` | 5 | 20 | big-endian | constant `2f6f6e7669662f6d656469615f73657276696365` | 0.79 |
| `field_03` | 25 | 1 | big-endian | constant `20` | 0.89 |
| `field_04` | 26 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.79 |
| `field_05` | 41 | 1 | big-endian | constant `20` | 0.89 |
| `field_06` | 42 | 28 | big-endian | masked (ip) | 0.79 |
| `field_07` | 70 | 1 | big-endian | constant `20` | 0.89 |
| `field_08` | 71 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.79 |
| `field_09` | 81 | 1 | big-endian | constant `20` | 0.89 |
| `field_10` | 82 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.79 |
| `field_11` | 121 | 1 | big-endian | constant `20` | 0.89 |
| `field_12` | 122 | 5 | big-endian | constant `677a69702c` | 0.79 |
| `field_13` | 127 | 1 | big-endian | constant `20` | 0.89 |
| `field_14` | 128 | 8 | big-endian | constant `6465666c6174652c` | 0.79 |
| `field_15` | 136 | 1 | big-endian | constant `20` | 0.89 |
| `field_16` | 137 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.79 |
| `field_17` | 150 | 1 | big-endian | constant `20` | 0.89 |
| `field_18` | 151 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.79 |
| `field_19` | 167 | 1 | big-endian | constant `20` | 0.89 |
| `field_20` | 168 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.79 |
| `field_21` | 191 | 1 | big-endian | constant `20` | 0.89 |
| `field_22` | 192 | 66 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c2f47657450726f66696c6573220d0a436f6e74656e742d547970653a` | 0.79 |
| `field_23` | 258 | 1 | big-endian | constant `20` | 0.89 |
| `field_24` | 259 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.79 |
| `field_25` | 280 | 1 | big-endian | constant `20` | 0.89 |
| `field_26` | 281 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.79 |
| `field_27` | 295 | 1 | big-endian | constant `20` | 0.89 |
| `field_28` | 296 | 75 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c2f47657450726f66696c6573220d0a436f6e74656e742d4c656e6774683a` | 0.79 |
| `field_29` | 371 | 1 | big-endian | constant `20` | 0.89 |
| `field_30` | 372 | 12 | big-endian | constant `3934320d0a0d0a3c3f786d6c` | 0.79 |
| `field_31` | 384 | 1 | big-endian | constant `20` | 0.89 |
| `field_32` | 385 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.79 |
| `field_33` | 398 | 1 | big-endian | constant `20` | 0.89 |
| `field_34` | 399 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.79 |
| `field_35` | 436 | 1 | big-endian | constant `20` | 0.89 |
| `field_36` | 437 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.79 |
| `field_37` | 525 | 1 | big-endian | constant `20` | 0.89 |
| `field_38` | 526 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.79 |
| `field_39` | 691 | 1 | big-endian | masked (credential) | 0.89 |
| `field_40` | 692 | 160 | big-endian | string (ascii) | 0.79 |
| `field_41` | 852 | 1 | big-endian | constant `20` | 0.89 |
| `field_42` | 853 | 159 | big-endian | string (ascii) | 0.79 |
| `field_43` | 1012 | 1 | big-endian | constant `20` | 0.89 |
| `field_44` | 1013 | 220 | big-endian | string (ascii) | 0.79 |
| `field_45` | 1233 | 1 | big-endian | constant `20` | 0.89 |
| `field_46` | 1234 | 87 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c222f3e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.79 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/media_service#GetVideoSources`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.48 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.54 |
| `field_02` | 5 | 20 | big-endian | constant `2f6f6e7669662f6d656469615f73657276696365` | 0.48 |
| `field_03` | 25 | 1 | big-endian | constant `20` | 0.54 |
| `field_04` | 26 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.48 |
| `field_05` | 41 | 1 | big-endian | constant `20` | 0.54 |
| `field_06` | 42 | 28 | big-endian | masked (ip) | 0.48 |
| `field_07` | 70 | 1 | big-endian | constant `20` | 0.54 |
| `field_08` | 71 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.48 |
| `field_09` | 81 | 1 | big-endian | constant `20` | 0.54 |
| `field_10` | 82 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.48 |
| `field_11` | 121 | 1 | big-endian | constant `20` | 0.54 |
| `field_12` | 122 | 5 | big-endian | constant `677a69702c` | 0.48 |
| `field_13` | 127 | 1 | big-endian | constant `20` | 0.54 |
| `field_14` | 128 | 8 | big-endian | constant `6465666c6174652c` | 0.48 |
| `field_15` | 136 | 1 | big-endian | constant `20` | 0.54 |
| `field_16` | 137 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.48 |
| `field_17` | 150 | 1 | big-endian | constant `20` | 0.54 |
| `field_18` | 151 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.48 |
| `field_19` | 167 | 1 | big-endian | constant `20` | 0.54 |
| `field_20` | 168 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.48 |
| `field_21` | 191 | 1 | big-endian | constant `20` | 0.54 |
| `field_22` | 192 | 70 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c476574566964656f536f75726365732f220d0a436f6e74656e742d547970653a` | 0.48 |
| `field_23` | 262 | 1 | big-endian | constant `20` | 0.54 |
| `field_24` | 263 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.48 |
| `field_25` | 284 | 1 | big-endian | constant `20` | 0.54 |
| `field_26` | 285 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.48 |
| `field_27` | 299 | 1 | big-endian | constant `20` | 0.54 |
| `field_28` | 300 | 79 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c476574566964656f536f75726365732f220d0a436f6e74656e742d4c656e6774683a` | 0.48 |
| `field_29` | 379 | 1 | big-endian | constant `20` | 0.54 |
| `field_30` | 380 | 12 | big-endian | constant `3934360d0a0d0a3c3f786d6c` | 0.48 |
| `field_31` | 392 | 1 | big-endian | constant `20` | 0.54 |
| `field_32` | 393 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.48 |
| `field_33` | 406 | 1 | big-endian | constant `20` | 0.54 |
| `field_34` | 407 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.48 |
| `field_35` | 444 | 1 | big-endian | constant `20` | 0.54 |
| `field_36` | 445 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.48 |
| `field_37` | 533 | 1 | big-endian | constant `20` | 0.54 |
| `field_38` | 534 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.48 |
| `field_39` | 699 | 1 | big-endian | masked (credential) | 0.54 |
| `field_40` | 700 | 160 | big-endian | string (ascii) | 0.48 |
| `field_41` | 860 | 1 | big-endian | constant `20` | 0.54 |
| `field_42` | 861 | 159 | big-endian | string (ascii) | 0.48 |
| `field_43` | 1020 | 1 | big-endian | constant `20` | 0.54 |
| `field_44` | 1021 | 224 | big-endian | string (ascii) | 0.48 |
| `field_45` | 1245 | 1 | big-endian | constant `20` | 0.54 |
| `field_46` | 1246 | 87 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c222f3e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.48 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/media_service#GetStreamUri`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.60 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.67 |
| `field_02` | 5 | 20 | big-endian | constant `2f6f6e7669662f6d656469615f73657276696365` | 0.60 |
| `field_03` | 25 | 1 | big-endian | constant `20` | 0.67 |
| `field_04` | 26 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.60 |
| `field_05` | 41 | 1 | big-endian | constant `20` | 0.67 |
| `field_06` | 42 | 28 | big-endian | masked (ip) | 0.60 |
| `field_07` | 70 | 1 | big-endian | constant `20` | 0.67 |
| `field_08` | 71 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.60 |
| `field_09` | 81 | 1 | big-endian | constant `20` | 0.67 |
| `field_10` | 82 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.60 |
| `field_11` | 121 | 1 | big-endian | constant `20` | 0.67 |
| `field_12` | 122 | 5 | big-endian | constant `677a69702c` | 0.60 |
| `field_13` | 127 | 1 | big-endian | constant `20` | 0.67 |
| `field_14` | 128 | 8 | big-endian | constant `6465666c6174652c` | 0.60 |
| `field_15` | 136 | 1 | big-endian | constant `20` | 0.67 |
| `field_16` | 137 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.60 |
| `field_17` | 150 | 1 | big-endian | constant `20` | 0.67 |
| `field_18` | 151 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.60 |
| `field_19` | 167 | 1 | big-endian | constant `20` | 0.67 |
| `field_20` | 168 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.60 |
| `field_21` | 191 | 1 | big-endian | constant `20` | 0.67 |
| `field_22` | 192 | 67 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c2f47657453747265616d557269220d0a436f6e74656e742d547970653a` | 0.60 |
| `field_23` | 259 | 1 | big-endian | constant `20` | 0.67 |
| `field_24` | 260 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.60 |
| `field_25` | 281 | 1 | big-endian | constant `20` | 0.67 |
| `field_26` | 282 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.60 |
| `field_27` | 296 | 1 | big-endian | constant `20` | 0.67 |
| `field_28` | 297 | 76 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c2f47657453747265616d557269220d0a436f6e74656e742d4c656e6774683a` | 0.60 |
| `field_29` | 373 | 1 | big-endian | constant `20` | 0.67 |
| `field_30` | 374 | 13 | big-endian | constant `313233340d0a0d0a3c3f786d6c` | 0.60 |
| `field_31` | 387 | 1 | big-endian | constant `20` | 0.67 |
| `field_32` | 388 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.60 |
| `field_33` | 401 | 1 | big-endian | constant `20` | 0.67 |
| `field_34` | 402 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.60 |
| `field_35` | 439 | 1 | big-endian | constant `20` | 0.67 |
| `field_36` | 440 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.60 |
| `field_37` | 528 | 1 | big-endian | constant `20` | 0.67 |
| `field_38` | 529 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.60 |
| `field_39` | 694 | 1 | big-endian | masked (credential) | 0.67 |
| `field_40` | 695 | 160 | big-endian | string (ascii) | 0.60 |
| `field_41` | 855 | 1 | big-endian | constant `20` | 0.67 |
| `field_42` | 856 | 159 | big-endian | string (ascii) | 0.60 |
| `field_43` | 1015 | 1 | big-endian | constant `20` | 0.67 |
| `field_44` | 1016 | 221 | big-endian | string (ascii) | 0.60 |
| `field_45` | 1237 | 1 | big-endian | constant `20` | 0.67 |
| `field_46` | 1238 | 78 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c223e3c6e73303a53747265616d53657475703e3c6e73313a53747265616d` | 0.60 |
| `field_47` | 1316 | 1 | big-endian | constant `20` | 0.67 |
| `field_48` | 1317 | 84 | big-endian | constant `786d6c6e733a6e73313d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f736368656d61223e5254502d556e69636173743c2f6e73313a53747265616d3e3c6e73323a5472616e73706f7274` | 0.60 |
| `field_49` | 1401 | 1 | big-endian | constant `20` | 0.67 |
| `field_50` | 1402 | 214 | big-endian | string (ascii) | 0.60 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/media_service#GetSnapshotUri`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.60 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.67 |
| `field_02` | 5 | 20 | big-endian | constant `2f6f6e7669662f6d656469615f73657276696365` | 0.60 |
| `field_03` | 25 | 1 | big-endian | constant `20` | 0.67 |
| `field_04` | 26 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.60 |
| `field_05` | 41 | 1 | big-endian | constant `20` | 0.67 |
| `field_06` | 42 | 28 | big-endian | masked (ip) | 0.60 |
| `field_07` | 70 | 1 | big-endian | constant `20` | 0.67 |
| `field_08` | 71 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.60 |
| `field_09` | 81 | 1 | big-endian | constant `20` | 0.67 |
| `field_10` | 82 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.60 |
| `field_11` | 121 | 1 | big-endian | constant `20` | 0.67 |
| `field_12` | 122 | 5 | big-endian | constant `677a69702c` | 0.60 |
| `field_13` | 127 | 1 | big-endian | constant `20` | 0.67 |
| `field_14` | 128 | 8 | big-endian | constant `6465666c6174652c` | 0.60 |
| `field_15` | 136 | 1 | big-endian | constant `20` | 0.67 |
| `field_16` | 137 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.60 |
| `field_17` | 150 | 1 | big-endian | constant `20` | 0.67 |
| `field_18` | 151 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.60 |
| `field_19` | 167 | 1 | big-endian | constant `20` | 0.67 |
| `field_20` | 168 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.60 |
| `field_21` | 191 | 1 | big-endian | constant `20` | 0.67 |
| `field_22` | 192 | 69 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c2f476574536e617073686f74557269220d0a436f6e74656e742d547970653a` | 0.60 |
| `field_23` | 261 | 1 | big-endian | constant `20` | 0.67 |
| `field_24` | 262 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.60 |
| `field_25` | 283 | 1 | big-endian | constant `20` | 0.67 |
| `field_26` | 284 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.60 |
| `field_27` | 298 | 1 | big-endian | constant `20` | 0.67 |
| `field_28` | 299 | 78 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6d656469612f7773646c2f476574536e617073686f74557269220d0a436f6e74656e742d4c656e6774683a` | 0.60 |
| `field_29` | 377 | 1 | big-endian | constant `20` | 0.67 |
| `field_30` | 378 | 13 | big-endian | constant `313031310d0a0d0a3c3f786d6c` | 0.60 |
| `field_31` | 391 | 1 | big-endian | constant `20` | 0.67 |
| `field_32` | 392 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.60 |
| `field_33` | 405 | 1 | big-endian | constant `20` | 0.67 |
| `field_34` | 406 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.60 |
| `field_35` | 443 | 1 | big-endian | constant `20` | 0.67 |
| `field_36` | 444 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.60 |
| `field_37` | 532 | 1 | big-endian | constant `20` | 0.67 |
| `field_38` | 533 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.60 |
| `field_39` | 698 | 1 | big-endian | masked (credential) | 0.67 |
| `field_40` | 699 | 160 | big-endian | string (ascii) | 0.60 |
| `field_41` | 859 | 1 | big-endian | constant `20` | 0.67 |
| `field_42` | 860 | 159 | big-endian | string (ascii) | 0.60 |
| `field_43` | 1019 | 1 | big-endian | constant `20` | 0.67 |
| `field_44` | 1020 | 223 | big-endian | string (ascii) | 0.60 |
| `field_45` | 1243 | 1 | big-endian | constant `20` | 0.67 |
| `field_46` | 1244 | 153 | big-endian | string (ascii) | 0.60 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/ptz_service#GetStatus`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.30 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.33 |
| `field_02` | 5 | 18 | big-endian | constant `2f6f6e7669662f70747a5f73657276696365` | 0.30 |
| `field_03` | 23 | 1 | big-endian | constant `20` | 0.33 |
| `field_04` | 24 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.30 |
| `field_05` | 39 | 1 | big-endian | constant `20` | 0.33 |
| `field_06` | 40 | 28 | big-endian | masked (ip) | 0.30 |
| `field_07` | 68 | 1 | big-endian | constant `20` | 0.33 |
| `field_08` | 69 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.30 |
| `field_09` | 79 | 1 | big-endian | constant `20` | 0.33 |
| `field_10` | 80 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.30 |
| `field_11` | 119 | 1 | big-endian | constant `20` | 0.33 |
| `field_12` | 120 | 5 | big-endian | constant `677a69702c` | 0.30 |
| `field_13` | 125 | 1 | big-endian | constant `20` | 0.33 |
| `field_14` | 126 | 8 | big-endian | constant `6465666c6174652c` | 0.30 |
| `field_15` | 134 | 1 | big-endian | constant `20` | 0.33 |
| `field_16` | 135 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.30 |
| `field_17` | 148 | 1 | big-endian | constant `20` | 0.33 |
| `field_18` | 149 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.30 |
| `field_19` | 165 | 1 | big-endian | constant `20` | 0.33 |
| `field_20` | 166 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.30 |
| `field_21` | 189 | 1 | big-endian | constant `20` | 0.33 |
| `field_22` | 190 | 62 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f70747a2f7773646c2f476574537461747573220d0a436f6e74656e742d547970653a` | 0.30 |
| `field_23` | 252 | 1 | big-endian | constant `20` | 0.33 |
| `field_24` | 253 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.30 |
| `field_25` | 274 | 1 | big-endian | constant `20` | 0.33 |
| `field_26` | 275 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.30 |
| `field_27` | 289 | 1 | big-endian | constant `20` | 0.33 |
| `field_28` | 290 | 71 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f70747a2f7773646c2f476574537461747573220d0a436f6e74656e742d4c656e6774683a` | 0.30 |
| `field_29` | 361 | 1 | big-endian | constant `20` | 0.33 |
| `field_30` | 362 | 12 | big-endian | constant `3939390d0a0d0a3c3f786d6c` | 0.30 |
| `field_31` | 374 | 1 | big-endian | constant `20` | 0.33 |
| `field_32` | 375 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.30 |
| `field_33` | 388 | 1 | big-endian | constant `20` | 0.33 |
| `field_34` | 389 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.30 |
| `field_35` | 426 | 1 | big-endian | constant `20` | 0.33 |
| `field_36` | 427 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.30 |
| `field_37` | 515 | 1 | big-endian | constant `20` | 0.33 |
| `field_38` | 516 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.30 |
| `field_39` | 681 | 1 | big-endian | masked (credential) | 0.33 |
| `field_40` | 682 | 160 | big-endian | string (ascii) | 0.30 |
| `field_41` | 842 | 1 | big-endian | constant `20` | 0.33 |
| `field_42` | 843 | 159 | big-endian | string (ascii) | 0.30 |
| `field_43` | 1002 | 1 | big-endian | constant `20` | 0.33 |
| `field_44` | 1003 | 218 | big-endian | string (ascii) | 0.30 |
| `field_45` | 1221 | 1 | big-endian | constant `20` | 0.33 |
| `field_46` | 1222 | 146 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f70747a2f7773646c223e3c6e73303a50726f66696c65546f6b656e3e70726f66696c655f303c2f6e73303a50726f66696c65546f6b656e3e3c2f6e73303a4765745374617475733e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.30 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/ptz_service#ContinuousMove`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.30 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.33 |
| `field_02` | 5 | 18 | big-endian | constant `2f6f6e7669662f70747a5f73657276696365` | 0.30 |
| `field_03` | 23 | 1 | big-endian | constant `20` | 0.33 |
| `field_04` | 24 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.30 |
| `field_05` | 39 | 1 | big-endian | constant `20` | 0.33 |
| `field_06` | 40 | 28 | big-endian | masked (ip) | 0.30 |
| `field_07` | 68 | 1 | big-endian | constant `20` | 0.33 |
| `field_08` | 69 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.30 |
| `field_09` | 79 | 1 | big-endian | constant `20` | 0.33 |
| `field_10` | 80 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.30 |
| `field_11` | 119 | 1 | big-endian | constant `20` | 0.33 |
| `field_12` | 120 | 5 | big-endian | constant `677a69702c` | 0.30 |
| `field_13` | 125 | 1 | big-endian | constant `20` | 0.33 |
| `field_14` | 126 | 8 | big-endian | constant `6465666c6174652c` | 0.30 |
| `field_15` | 134 | 1 | big-endian | constant `20` | 0.33 |
| `field_16` | 135 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.30 |
| `field_17` | 148 | 1 | big-endian | constant `20` | 0.33 |
| `field_18` | 149 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.30 |
| `field_19` | 165 | 1 | big-endian | constant `20` | 0.33 |
| `field_20` | 166 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.30 |
| `field_21` | 189 | 1 | big-endian | constant `20` | 0.33 |
| `field_22` | 190 | 67 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f70747a2f7773646c2f436f6e74696e756f75734d6f7665220d0a436f6e74656e742d547970653a` | 0.30 |
| `field_23` | 257 | 1 | big-endian | constant `20` | 0.33 |
| `field_24` | 258 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.30 |
| `field_25` | 279 | 1 | big-endian | constant `20` | 0.33 |
| `field_26` | 280 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.30 |
| `field_27` | 294 | 1 | big-endian | constant `20` | 0.33 |
| `field_28` | 295 | 76 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f70747a2f7773646c2f436f6e74696e756f75734d6f7665220d0a436f6e74656e742d4c656e6774683a` | 0.30 |
| `field_29` | 371 | 1 | big-endian | constant `20` | 0.33 |
| `field_30` | 372 | 13 | big-endian | constant `313131340d0a0d0a3c3f786d6c` | 0.30 |
| `field_31` | 385 | 1 | big-endian | constant `20` | 0.33 |
| `field_32` | 386 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.30 |
| `field_33` | 399 | 1 | big-endian | constant `20` | 0.33 |
| `field_34` | 400 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.30 |
| `field_35` | 437 | 1 | big-endian | constant `20` | 0.33 |
| `field_36` | 438 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.30 |
| `field_37` | 526 | 1 | big-endian | constant `20` | 0.33 |
| `field_38` | 527 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.30 |
| `field_39` | 692 | 1 | big-endian | masked (credential) | 0.33 |
| `field_40` | 693 | 160 | big-endian | string (ascii) | 0.30 |
| `field_41` | 853 | 1 | big-endian | constant `20` | 0.33 |
| `field_42` | 854 | 159 | big-endian | string (ascii) | 0.30 |
| `field_43` | 1013 | 1 | big-endian | constant `20` | 0.33 |
| `field_44` | 1014 | 223 | big-endian | string (ascii) | 0.30 |
| `field_45` | 1237 | 1 | big-endian | constant `20` | 0.33 |
| `field_46` | 1238 | 120 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f70747a2f7773646c223e3c6e73303a50726f66696c65546f6b656e3e70726f66696c655f303c2f6e73303a50726f66696c65546f6b656e3e3c6e73303a56656c6f636974793e3c6e73313a50616e54696c74` | 0.30 |
| `field_47` | 1358 | 1 | big-endian | constant `20` | 0.33 |
| `field_48` | 1359 | 45 | big-endian | constant `786d6c6e733a6e73313d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f736368656d6122` | 0.30 |
| `field_49` | 1404 | 1 | big-endian | constant `20` | 0.33 |
| `field_50` | 1405 | 7 | big-endian | constant `783d22302e3122` | 0.30 |
| `field_51` | 1412 | 1 | big-endian | constant `20` | 0.33 |
| `field_52` | 1413 | 81 | big-endian | constant `793d22302e30222f3e3c2f6e73303a56656c6f636974793e3c2f6e73303a436f6e74696e756f75734d6f76653e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.30 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/ptz_service#Stop`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.30 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.33 |
| `field_02` | 5 | 18 | big-endian | constant `2f6f6e7669662f70747a5f73657276696365` | 0.30 |
| `field_03` | 23 | 1 | big-endian | constant `20` | 0.33 |
| `field_04` | 24 | 15 | big-endian | constant `485454502f312e310d0a486f73743a` | 0.30 |
| `field_05` | 39 | 1 | big-endian | constant `20` | 0.33 |
| `field_06` | 40 | 28 | big-endian | masked (ip) | 0.30 |
| `field_07` | 68 | 1 | big-endian | constant `20` | 0.33 |
| `field_08` | 69 | 10 | big-endian | constant `5a6565702f342e332e33` | 0.30 |
| `field_09` | 79 | 1 | big-endian | constant `20` | 0.33 |
| `field_10` | 80 | 39 | big-endian | constant `287777772e707974686f6e2d7a6565702e6f7267290d0a4163636570742d456e636f64696e673a` | 0.30 |
| `field_11` | 119 | 1 | big-endian | constant `20` | 0.33 |
| `field_12` | 120 | 5 | big-endian | constant `677a69702c` | 0.30 |
| `field_13` | 125 | 1 | big-endian | constant `20` | 0.33 |
| `field_14` | 126 | 8 | big-endian | constant `6465666c6174652c` | 0.30 |
| `field_15` | 134 | 1 | big-endian | constant `20` | 0.33 |
| `field_16` | 135 | 13 | big-endian | constant `7a7374640d0a4163636570743a` | 0.30 |
| `field_17` | 148 | 1 | big-endian | constant `20` | 0.33 |
| `field_18` | 149 | 16 | big-endian | constant `2a2f2a0d0a436f6e6e656374696f6e3a` | 0.30 |
| `field_19` | 165 | 1 | big-endian | constant `20` | 0.33 |
| `field_20` | 166 | 23 | big-endian | constant `6b6565702d616c6976650d0a534f4150416374696f6e3a` | 0.30 |
| `field_21` | 189 | 1 | big-endian | constant `20` | 0.33 |
| `field_22` | 190 | 57 | big-endian | constant `22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f70747a2f7773646c2f53746f70220d0a436f6e74656e742d547970653a` | 0.30 |
| `field_23` | 247 | 1 | big-endian | constant `20` | 0.33 |
| `field_24` | 248 | 21 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c3b` | 0.30 |
| `field_25` | 269 | 1 | big-endian | constant `20` | 0.33 |
| `field_26` | 270 | 14 | big-endian | constant `636861727365743d7574662d383b` | 0.30 |
| `field_27` | 284 | 1 | big-endian | constant `20` | 0.33 |
| `field_28` | 285 | 66 | big-endian | constant `616374696f6e3d22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f70747a2f7773646c2f53746f70220d0a436f6e74656e742d4c656e6774683a` | 0.30 |
| `field_29` | 351 | 1 | big-endian | constant `20` | 0.33 |
| `field_30` | 352 | 13 | big-endian | constant `313034350d0a0d0a3c3f786d6c` | 0.30 |
| `field_31` | 365 | 1 | big-endian | constant `20` | 0.33 |
| `field_32` | 366 | 13 | big-endian | constant `76657273696f6e3d27312e3027` | 0.30 |
| `field_33` | 379 | 1 | big-endian | constant `20` | 0.33 |
| `field_34` | 380 | 37 | big-endian | constant `656e636f64696e673d277574662d38273f3e0a3c736f61702d656e763a456e76656c6f7065` | 0.30 |
| `field_35` | 417 | 1 | big-endian | constant `20` | 0.33 |
| `field_36` | 418 | 88 | big-endian | constant `786d6c6e733a736f61702d656e763d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c736f61702d656e763a4865616465723e3c777373653a5365637572697479` | 0.30 |
| `field_37` | 506 | 1 | big-endian | constant `20` | 0.33 |
| `field_38` | 507 | 165 | big-endian | constant `786d6c6e733a777373653d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7365636578742d312e302e787364223e3c777373653a557365726e616d65546f6b656e3e3c777373653a557365726e616d653e61646d696e3c2f777373653a557365726e616d653e3c777373653a50617373776f7264` | 0.30 |
| `field_39` | 672 | 1 | big-endian | masked (credential) | 0.33 |
| `field_40` | 673 | 160 | big-endian | string (ascii) | 0.30 |
| `field_41` | 833 | 1 | big-endian | constant `20` | 0.33 |
| `field_42` | 834 | 159 | big-endian | string (ascii) | 0.30 |
| `field_43` | 993 | 1 | big-endian | constant `20` | 0.33 |
| `field_44` | 994 | 213 | big-endian | string (ascii) | 0.30 |
| `field_45` | 1207 | 1 | big-endian | constant `20` | 0.33 |
| `field_46` | 1208 | 197 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f70747a2f7773646c223e3c6e73303a50726f66696c65546f6b656e3e70726f66696c655f303c2f6e73303a50726f66696c65546f6b656e3e3c6e73303a50616e54696c743e747275653c2f6e73303a50616e54696c743e3c6e73303a5a6f6f6d3e747275653c2f6e73303a5a6f6f6d3e3c2f6e73303a53746f703e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.30 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/imaging_service`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_200`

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
| `field_44` | 1034 | 227 | big-endian | constant `786d6c6e733a7773753d22687474703a2f2f646f63732e6f617369732d6f70656e2e6f72672f7773732f323030342f30312f6f617369732d3230303430312d7773732d777373656375726974792d7574696c6974792d312e302e787364223e323032362d31322d30325431353a31373a34382b30303a30303c2f7773753a437265617465643e3c2f777373653a557365726e616d65546f6b656e3e3c2f777373653a53656375726974793e3c2f736f61702d656e763a4865616465723e3c736f61702d656e763a426f64793e3c6e73303a476574496d6167696e6753657474696e6773` | 0.30 |
| `field_45` | 1261 | 1 | big-endian | constant `20` | 0.33 |
| `field_46` | 1262 | 172 | big-endian | constant `786d6c6e733a6e73303d22687474703a2f2f7777772e6f6e7669662e6f72672f76657232302f696d6167696e672f7773646c223e3c6e73303a566964656f536f75726365546f6b656e3e766964656f5f736f757263655f303c2f6e73303a566964656f536f75726365546f6b656e3e3c2f6e73303a476574496d6167696e6753657474696e67733e3c2f736f61702d656e763a426f64793e3c2f736f61702d656e763a456e76656c6f70653e` | 0.30 |

Examples are withheld: this type has fields marked sensitive.

## Message type `to_device.key_/onvif/device_service#NoSuchMethod`

- Direction: client to device
- Role: request
- Opcode: none
- Answered by: `from_device.key_400`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 4 | big-endian | constant `504f5354` | 0.30 |
| `field_01` | 4 | 1 | big-endian | constant `20` | 0.33 |
| `field_02` | 5 | 21 | big-endian | constant `2f6f6e7669662f6465766963655f73657276696365` | 0.30 |
| `field_03` | 26 | 1 | big-endian | constant `20` | 0.33 |
| `field_04` | 27 | 26 | big-endian | constant `485454502f312e310d0a4163636570742d456e636f64696e673a` | 0.30 |
| `field_05` | 53 | 1 | big-endian | constant `20` | 0.33 |
| `field_06` | 54 | 25 | big-endian | constant `6964656e746974790d0a436f6e74656e742d4c656e6774683a` | 0.30 |
| `field_07` | 79 | 1 | big-endian | constant `20` | 0.33 |
| `field_08` | 80 | 10 | big-endian | constant `3138330d0a486f73743a` | 0.30 |
| `field_09` | 90 | 1 | big-endian | constant `20` | 0.33 |
| `field_10` | 91 | 28 | big-endian | masked (ip) | 0.30 |
| `field_11` | 119 | 1 | big-endian | constant `20` | 0.33 |
| `field_12` | 120 | 33 | big-endian | constant `507974686f6e2d75726c6c69622f332e31340d0a436f6e74656e742d547970653a` | 0.30 |
| `field_13` | 153 | 1 | big-endian | constant `20` | 0.33 |
| `field_14` | 154 | 33 | big-endian | constant `6170706c69636174696f6e2f736f61702b786d6c0d0a436f6e6e656374696f6e3a` | 0.30 |
| `field_15` | 187 | 1 | big-endian | constant `20` | 0.33 |
| `field_16` | 188 | 14 | big-endian | constant `636c6f73650d0a0d0a3c3f786d6c` | 0.30 |
| `field_17` | 202 | 1 | big-endian | constant `20` | 0.33 |
| `field_18` | 203 | 26 | big-endian | constant `76657273696f6e3d22312e30223f3e3c733a456e76656c6f7065` | 0.30 |
| `field_19` | 229 | 1 | big-endian | constant `20` | 0.33 |
| `field_20` | 230 | 75 | big-endian | constant `786d6c6e733a733d22687474703a2f2f7777772e77332e6f72672f323030332f30352f736f61702d656e76656c6f7065223e3c733a426f64793e3c7464733a4e6f537563684d6574686f64` | 0.30 |
| `field_21` | 305 | 1 | big-endian | constant `20` | 0.33 |
| `field_22` | 306 | 74 | big-endian | constant `786d6c6e733a7464733d22687474703a2f2f7777772e6f6e7669662e6f72672f76657231302f6465766963652f7773646c222f3e3c2f733a426f64793e3c2f733a456e76656c6f70653e` | 0.30 |

Examples are withheld: this type has fields marked sensitive.

## Message type `from_device.key_200`

- Direction: device to client
- Role: response
- Opcode: none
- Responds to: `to_device.key_/onvif/device_service#GetCapabilities`, `to_device.key_/onvif/device_service#GetDeviceInformation`, `to_device.key_/onvif/device_service#GetServices`, `to_device.key_/onvif/device_service#GetSystemDateAndTime`, `to_device.key_/onvif/imaging_service`, `to_device.key_/onvif/media_service#GetProfiles`, `to_device.key_/onvif/media_service#GetSnapshotUri`, `to_device.key_/onvif/media_service#GetStreamUri`, `to_device.key_/onvif/media_service#GetVideoSources`, `to_device.key_/onvif/ptz_service#ContinuousMove`, `to_device.key_/onvif/ptz_service#GetStatus`, `to_device.key_/onvif/ptz_service#Stop`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 97 | big-endian | constant `485454502f312e3120323030204f4b0d0a436f6e74656e742d547970653a206170706c69636174696f6e2f736f61702b786d6c3b20636861727365743d7574662d380d0a446174653a205765642c2030322044656320323032362031353a31373a` | 0.72 |
| `field_01` | 97 | 2 | big-endian | volatile | 0.80 |
| `field_02` | 99 | 6 | big-endian | constant `20474d540d0a` | 0.72 |
| `field_03` | 105 | 6 | big-endian | string (ascii) | 0.60 |
| `field_04` | 111 | 4 | big-endian | string (ascii) | 0.56 |
| `field_05` | 115 | 2 | big-endian | constant `6e67` | 0.90 |
| `field_06` | 117 | 5 | big-endian | string (ascii) | 0.60 |
| `field_07` | 122 | 2 | big-endian | enumeration {3338, 12341, 12596, 12599, 12850, 13108, 13620, 13880, 14132, 14391, 14647} | 0.56 |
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
- Responds to: `to_device.key_/onvif/device_service#NoSuchMethod`, `to_device.key_/onvif/device_service#GetCapabilities`

| Field | Offset | Width | Endianness | Class | Confidence |
|---|---|---|---|---|---|
| `field_00` | 0 | 107 | big-endian | constant `485454502f312e31203430302042616420526571756573740d0a436f6e74656e742d547970653a206170706c69636174696f6e2f736f61702b786d6c3b20636861727365743d7574662d380d0a446174653a205765642c2030322044656320323032362031353a31373a34` | 0.43 |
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

- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_00` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_02` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_04` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_05` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_06` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_07` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_08` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_09` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_10` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_11` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_12` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_13` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_14` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_15` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_16` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_17` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_18` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_19` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_20` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_21` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_22` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_23` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_24` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_25` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_26` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_27` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_28` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_29` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_30` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_31` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_32` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_33` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_34` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_35` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_36` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_37` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_38` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_39` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_40` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_41` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_42` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_43` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_44` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_45` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetDeviceInformation.field_46` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_00` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_02` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_04` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_05` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_06` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_07` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_08` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_09` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_10` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_11` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_12` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_13` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_14` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_15` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_16` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_17` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_18` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_19` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_20` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_21` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_22` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_23` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_24` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_25` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_26` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_27` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_28` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_29` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_30` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_31` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_32` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_33` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_34` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_35` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_36` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_37` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_38` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_39` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_40` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_41` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_42` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_43` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_44` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_45` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetServices.field_46` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_00` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_02` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_04` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_05` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_06` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_07` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_08` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_09` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_10` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_11` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_12` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_13` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_14` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_15` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_16` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_17` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_18` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_19` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_20` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_21` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_22` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_23` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_24` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_25` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_26` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_27` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_28` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_29` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_30` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_31` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_32` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_33` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_34` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_35` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_36` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_37` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_38` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_39` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_40` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_41` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_42` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_43` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_44` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_45` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#GetSystemDateAndTime.field_46` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_00` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_01` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_02` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_03` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_04` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_05` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_06` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_07` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_08` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_09` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_10` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_11` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_12` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_13` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_14` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_15` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_16` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_17` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_18` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_19` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_20` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_21` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_22` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_23` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_24` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_25` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_26` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_27` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_28` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_29` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_30` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_31` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_32` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_33` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_34` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_35` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_36` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_37` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_38` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_39` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_40` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_41` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_42` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_43` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_44` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_45` has confidence 0.54 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetVideoSources.field_46` has confidence 0.48 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_00` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_01` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_02` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_03` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_04` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_05` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_06` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_07` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_08` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_09` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_10` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_11` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_12` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_13` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_14` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_15` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_16` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_17` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_18` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_19` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_20` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_21` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_22` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_23` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_24` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_25` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_26` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_27` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_28` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_29` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_30` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_31` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_32` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_33` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_34` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_35` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_36` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_37` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_38` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_39` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_40` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_41` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_42` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_43` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_44` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_45` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_46` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_47` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_48` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_49` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetStreamUri.field_50` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_00` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_01` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_02` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_03` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_04` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_05` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_06` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_07` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_08` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_09` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_10` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_11` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_12` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_13` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_14` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_15` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_16` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_17` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_18` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_19` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_20` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_21` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_22` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_23` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_24` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_25` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_26` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_27` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_28` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_29` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_30` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_31` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_32` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_33` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_34` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_35` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_36` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_37` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_38` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_39` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_40` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_41` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_42` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_43` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_44` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_45` has confidence 0.67 (below 0.70).
- Low confidence: `to_device.key_/onvif/media_service#GetSnapshotUri.field_46` has confidence 0.60 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_00` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_02` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_04` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_05` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_06` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_07` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_08` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_09` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_10` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_11` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_12` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_13` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_14` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_15` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_16` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_17` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_18` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_19` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_20` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_21` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_22` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_23` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_24` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_25` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_26` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_27` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_28` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_29` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_30` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_31` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_32` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_33` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_34` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_35` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_36` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_37` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_38` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_39` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_40` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_41` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_42` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_43` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_44` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_45` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#GetStatus.field_46` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_00` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_02` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_04` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_05` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_06` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_07` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_08` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_09` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_10` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_11` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_12` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_13` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_14` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_15` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_16` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_17` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_18` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_19` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_20` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_21` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_22` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_23` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_24` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_25` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_26` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_27` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_28` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_29` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_30` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_31` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_32` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_33` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_34` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_35` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_36` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_37` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_38` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_39` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_40` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_41` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_42` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_43` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_44` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_45` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_46` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_47` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_48` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_49` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_50` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_51` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#ContinuousMove.field_52` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_00` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_02` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_04` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_05` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_06` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_07` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_08` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_09` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_10` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_11` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_12` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_13` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_14` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_15` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_16` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_17` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_18` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_19` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_20` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_21` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_22` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_23` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_24` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_25` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_26` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_27` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_28` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_29` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_30` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_31` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_32` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_33` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_34` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_35` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_36` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_37` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_38` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_39` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_40` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_41` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_42` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_43` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_44` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_45` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/ptz_service#Stop.field_46` has confidence 0.30 (below 0.70).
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
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_00` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_01` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_02` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_03` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_04` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_05` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_06` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_07` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_08` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_09` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_10` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_11` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_12` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_13` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_14` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_15` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_16` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_17` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_18` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_19` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_20` has confidence 0.30 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_21` has confidence 0.33 (below 0.70).
- Low confidence: `to_device.key_/onvif/device_service#NoSuchMethod.field_22` has confidence 0.30 (below 0.70).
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
- Unexplained fields: `from_device.key_400` has 1 field(s) of class `unknown`.
- Unexplained messages: 58 not covered by any type (#1, #5, #7, #9, #11, #13, #15, #17, #19, #21, #25, #28, #31, #34, #37, #40, #43, #46, #49, #52, #55, #58, #61, #63, #67, #69, #75, #79, #83, #85, #87, #91, #94, #97, #101, #103, #106, #109, #112, #115, #118, #121, #124, #127, #129, #131, #133, #137, #141, #143, #147, #150, #153, #155, #157, #159, #161, #163).
