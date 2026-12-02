# camera-onvif — v0.4.0

Câmera IP com ONVIF (SOAP sobre HTTP) e RTSP com autenticação digest.

Simulador gerado pelo Camazotz v0.4.0 (`camazotz emit simulator`, commit `3c7da7a`) a partir das capturas do alvo
`target-02`. A especificação e a gravação vão embutidas no executável. Fica fora do clone do Camazotz: nada daqui vai
para o git do Camazotz.

- `bin/camera-onvif`: executável pronto (Linux x86_64, release).
- `src/`: o crate Rust gerado. O comportamento próprio do dispositivo entra em `src/src/hooks.rs`, e `cargo build --release`
  dentro de `src/` recompila (depende do Camazotz por git, no mesmo commit).
- `medida/`: fidelidade e cobertura medidas na rodada de origem.

## Rodar

```
./bin/camera-onvif
```

`--help` lista as opções (as mesmas do `camazotz simulate`). A senha do ONVIF não vem no pacote: passe `--password-file <arquivo>` (o arquivo fica fora do git).

| Canal | Rodada de origem | Gravação | Porta padrão |
|---|---|---|---|
| `onvif` | `targets/target-02/runs/2026-12-02-v0.4.0-final-onvif` | session.rec | 22581 |
| `rtsp` | `targets/target-02/runs/2026-12-02-v0.4.0-final` | session.rec | 22554 |

## `--help`

```
Simulated device `camera-onvif`: every channel of the target, each with its specification and recording built in

Usage: camera-onvif [OPTIONS]

Options:
      --spec <FILE>
          Specification (JSON) to use instead of the built-in one; needs --channel

      --recording <FILE>
          Conversation to replay instead of the built-in one (a capture, a relay recording, or JSON lines); needs --channel

      --listen <[CHANNEL=]ADDR>
          Act as the device and listen on this address

      --connect <[CHANNEL=]ADDR>
          Act as the device and dial this address

      --log <[CHANNEL=]FILE>
          Session log (JSON lines). Without it the log goes to stdout

      --state-policy <POLICY>
          What to do with a request the specification's state machine does not expect in the current state: `lenient` answers by replay and logs the deviation; `strict` does not answer, logs it, and keeps the loop closed until the handshake and authentication are done
          
          [default: lenient]

      --timing <MODE>
          How the simulator treats the timing measured in the capture: `recorded` (response delays, rhythm of device-initiated messages, silence, reconnection), `none` (as fast as possible) or `scaled:F` (F times the recorded durations)
          
          [default: recorded]

      --seed <N>
          Seed of the timing jitter; the same seed repeats the same run. Without it a new seed is drawn and printed

      --events <[CHANNEL=]FILE>
          Scripted device-initiated messages (TOML, or JSON when the file ends in `.json`)

      --state-dir <[CHANNEL=]DIR>
          Directory that keeps the device's data between runs, one editable JSON file per device. Without it the state lives in memory and is lost on exit

      --password-file <[CHANNEL=]FILE>
          File whose first line is the password of the recorded client. When a request proves the password with a digest over its own values, the simulator checks that digest and answers a wrong one with the recorded refusal

      --serial <SERIAL>
          Serial the simulated device reports instead of the recorded one (same width; text)

      --mac <MAC>
          MAC address the simulated device reports instead of the recorded one (12 hex digits, any separator)

      --identity-file <FILE>
          JSON file with an identity (`{"serial": ..., "mac": ...}`) or a list of them, one per instance

      --identity-seed <N>
          Seed of the fictitious identity used for whatever the identity does not give (same seed, same identity)
          
          [default: 0]

      --allow-captured-identity
          Serve an identifier seen in the capture. Without an identity, serve the recorded one as is

      --instances <N>
          Simulate N devices in this process, each with its own identity and state (server role: one port per instance, from the listen port up)

      --udp-retransmit-ms <MS>
          UDP server role: an identical request within this many milliseconds of the previous one is a retransmission and gets the same response (1 to 3600000). Only request types whose responses echo the request id count. Without it the window is twice the recorded response time, and never under 1 s

      --no-reconnect
          Client role (`--connect`): do not dial again when the connection ends. By default the simulator redials after the recorded reconnect delay or, without a timing model, with a 1 s to 30 s exponential backoff, until Ctrl-C

      --filter <TERM>
          Keep only packets matching the term; repeat to combine (terms of different kinds are ANDed, repeated terms of one kind are alternatives): `ip=<address>`, `port=<port>`, `transport=tcp|udp`

      --manifest <FILE>
          Target manifest (`manifest.toml`): supplies the device role, port and transport

      --channel <NAME>
          Serve only this channel

      --role <ROLE>
          Device role when there is no manifest: `server` (the client connects to it) or `client` (it dials out)

          Possible values:
          - server: O cliente conecta no dispositivo
          - client: O dispositivo disca para o servidor

      --udp-idle-ms <MS>
          UDP captures: a gap above this many milliseconds between two datagrams of the same endpoint pair starts a new session (1 to 3600000)
          
          [default: 60000]

      --tls-keylog <FILE>
          Decrypt TLS sessions with this key log (`SSLKEYLOGFILE` format)

      --decrypt-plugin <EXECUTABLE>
          Decrypt with this cipher plugin (a program that talks JSON lines on its standard input and output)

      --decrypt-plugin-arg <ARG>
          One argument for the plugin, in order; repeat for several

      --decrypt-plugin-timeout-ms <MS>
          Longest wait for one plugin answer, in milliseconds (100 to 600000, default 5000); overrides the manifest

  -h, --help
          Print help (see a summary with '-h')
```
