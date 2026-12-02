# Experiment schema

An experiment is a YAML file plus a TOML device profile. The YAML names the target, transport, typed inputs, reusable measurement sequences, and ordered phases. The TOML profile names stops and optional image checks.

[Operations](operations.md) describes each `op`. This page describes the containers, fields, defaults, and path rules.

All addresses, ports, ELF paths, hashes, and stop names in the examples are placeholders. Replace them with values for your target. Writes, resets, and power commands can change target state; only run experiments and profiles you trust.

## Top level

```yaml
name: capture
device: ../devices/example.toml
transport:
  gdb:
    endpoint: "127.0.0.1:3333"
    elf: "firmware.elf"
phases:
  - name: baseline
    ops:
      - { op: stop, at: checkpoint }
      - { op: capture, name: pc, expr: "$pc" }
```

| Field | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | string | yes | — | Experiment name; also the evidence-directory prefix. Use a simple name without path separators. |
| `device` | string | yes | — | Device profile path, resolved relative to the YAML file's directory. |
| `transport` | mapping | yes | — | Transport selection; see below. Subfields are optional. |
| `phases` | list | no | empty | Ordered phases. |
| `parameters` | map | no | empty | Typed inputs resolved before execution. |
| `measurements` | map | no | empty | Named reusable operation lists. |

`Parameter` entries reject unknown fields. Other mappings currently ignore unknown fields, so a misspelled key outside `parameters` may parse without taking effect.

## Transport

```yaml
transport:
  gdb:
    endpoint: "127.0.0.1:3333"
    elf: "firmware.elf"
    timeout_ms: 10000
  openocd:
    config: ["board/stm32f4x.cfg"]
    start: true
```

| Transport | Field | Required | Default | Meaning |
|---|---|---|---|---|
| `gdb` | `endpoint` | yes | — | GDB remote endpoint, for example `127.0.0.1:3333`. |
| `gdb` | `elf` | yes | — | ELF path relative to the working directory. |
| `gdb` | `timeout_ms` | no | `10000` | Default value restored after a per-op timeout override. The GDB backend itself starts with a 10-second inactivity timeout; the CLI does not currently apply this field at attach. |
| `probe` | `chip` | yes | — | probe-rs target name, for example `esp32c6`. |
| `probe` | `elf` | no | none | Optional ELF for image checks. |
| `probe` | `timeout_ms` | no | `5000` | probe-rs halt, wait, and reset bound. |
| `serial` | `port` | yes | — | Serial device path. |
| `serial` | `baud` | yes | — | Baud rate; no supported-rate validation is performed. |
| `openocd` | `config` | yes | — | OpenOCD configuration entries. Entries beginning with `-` are passed as written; other entries are passed as `-f <entry>`. |
| `openocd` | `host` | no | local | Remote host; with `start: true`, elab runs OpenOCD over ssh and tunnels ports. |
| `openocd` | `user` | no | none | Optional ssh user for `host`. |
| `openocd` | `gdb_port` | no | `3333` | GDB port. |
| `openocd` | `telnet_port` | no | `4444` | Telnet port, also used by `flash_read`. |
| `openocd` | `start` | no | `false` | Start OpenOCD when no server is listening; elab stops only the instance it started. |

Behavior and caveats:

- `run` selects `probe` first, then `gdb`, otherwise a no-debug machine. Configuring both `probe` and `gdb` selects probe for execution.
- `check` and `stamp` choose the GDB ELF first, then `probe.elf`; this differs from `run`'s probe-first selection.
- `serial` is opened before the debug transport and the run waits 1.5 seconds. Serial operations also work alongside GDB or probe-rs.
- `openocd` lifecycle management applies to the GDB transport. With `start: false`, elab only verifies that a server is already listening. It detects an existing server by checking the configured ports and the OpenOCD banner, and supports remote OpenOCD over ssh.
- With `start: true`, elab executes OpenOCD locally or over ssh. Profiles are not sandboxed; only run specifications and profiles you trust.
- `transport` is required, but it may be an empty mapping. Without a debug or serial transport, only host-side ops can run.
- Image checks: when the GDB backend is selected, it always checks the configured `[image]` fields. Probe checks only when `probe.elf` is supplied. A serial-only run performs none.

Probe support is experimental and exists only in binaries built with `--features probe`. It accepts numeric literals and `$pc` for expressions, rejects conditional stops and symbol expressions, and does not implement `watch`, `backtrace`, `write_reg`, or `flash_read`.

## Parameters

```yaml
parameters:
  address: { kind: address }
  value: { kind: u8, default: 0 }
```

Each entry has a required `kind` and an optional string or numeric `default`.

| Kind | Accepted input | Range / note |
|---|---|---|
| `address` | decimal or `0x` hex | 64-bit unsigned. |
| `u8`, `u32`, `u64` | decimal or `0x` hex | Width-limited unsigned. |
| `i8`, `i32`, `i64` | decimal only | Width-limited signed. |
| `f32`, `f64` | decimal floating point | Must be finite; `f32` must also survive conversion to `f32`. |

A parameter without a default is required. Parameter names must be nonempty and use only ASCII letters, digits, or underscores. Supply a value with `--set name=value`:

```bash
elab check experiments/ram-compare.yaml --set address=0x20000000 --set value=1
```

Unknown, duplicate, missing, and invalid overrides fail before any transport is opened. Resolved values are stored in the run's `parameters` event and manifest. Substitution is static over string values, so a value cannot introduce new operations or keys. Use different names for parameters and runtime captures.

## Measurements

```yaml
measurements:
  byte:
    - { op: capture, name: current_byte, expr: "*(unsigned char*)${address}" }
    - { op: attachment, name: bytes, at: "${address}", len: 1 }
```

A measurement is an ordered list of operations. Reference it with `{ op: measure, name: byte }`, which expands in place before the transport is opened. Nested measurements work; recursive or unknown names fail. Expansion is capped at 100,000 operations. A definition that is never referenced has no effect. Every stop and resume remains explicit; reused measurements do not make observations simultaneous.

## Phases and repeat

```yaml
phases:
  - name: sample
    repeat: 8
    ops:
      - { op: halt }
      - { op: attachment, name: words, at: "0x20000000", len: 24 }
      - { op: resume }
      - { op: sleep, ms: 500 }
```

| Field | Required | Default | Meaning |
|---|---|---|---|
| `name` | yes | — | Phase name; must be unique in the experiment. |
| `repeat` | no | `1` | Positive execution count within one transport session. |
| `ops` | yes | — | Ordered operation list. |

With `repeat: 1`, events use the phase name unchanged. With a larger count, iterations are named `sample[1]` through `sample[8]`, and observations and comparison references use those labels. Repeated attachment names receive unique filenames.

The runner executes all iterations in one session. There is no implicit halt, resume, or reset between phases or iterations; add those operations explicitly. `check` rejects duplicate phase names and zero repeats but does not resolve stop names or symbol expressions.

## Device profile

```toml
name = "example"
description = "GDB template: replace the checkpoint address for your firmware"
endian = "little"

[image]
# elf_sha256 = "<64-character SHA-256>"
# verify = [{ addr = 0x08000100, n = 16 }]

[stops]
checkpoint = { addr = 0x08000100 }
```

| Field | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | string | yes | — | Profile name, printed by `elab devices`. |
| `description` | string | no | empty | Human description. |
| `endian` | `"little"` or `"big"` | no | `"little"` | Byte order for multi-byte `write` encoding. |
| `image` | table | yes | — | May be empty; empty means no identity checks. |
| `published` | table | no | none | Sample definition used by `published` ops without inline fields. |
| `channels` | array of tables | no | empty | Published channel definitions. |
| `power` | table | no | none | Host power-cycle command. |
| `stops` | table | yes | — | May be empty; names used by `stop` and `published`. |

### `[image]`

```toml
[image]
elf_sha256 = "9cf8..."
verify = [{ addr = "&esp_app_desc.app_elf_sha256", n = 32 }]

[image.model]
addr = 0x20000000
size = 4096
sha256 = "<64-character SHA-256>"
```

| Field | Required | Meaning |
|---|---|---|
| `elf_sha256` | no | Full SHA-256 of the transport ELF file. |
| `verify` | no | List of `{ addr, n }` live-memory ranges compared with the ELF. |
| `model` | no | `{ addr, size, sha256 }` memory region hash. |

`addr` accepts a TOML integer or a symbol-expression string such as `"&symbol"`. Symbol forms are resolved by GDB at run time; probe-rs cannot resolve them.

Check order is ELF hash, then each verify range, then the model hash. A verify range must be inside a file-backed `PT_LOAD` segment; zero-filled memory is not a suitable code-verification range. Checks are only as strong as the profile: an empty `[image]` skips identity verification, and checks do not prevent the target from changing after attachment. `elab stamp <SPEC>` computes the ELF SHA-256 and rewrites the profile's `elf_sha256`.

### `[published]` and `[[channels]]`

```toml
[published]
x = "stats.input"
count = "stats.count"

[[channels]]
name = "output"
value = "stats.output"
```

`x` identifies a sample and `count` is a completed-inference counter; both are required strings inside `[published]`. Each `[[channels]]` entry requires `name` and `value`. These expressions are evaluated through the transport; GDB supports symbols, while probe-rs is limited to numeric forms and `$pc`.

A `published` operation with inline `x`, `count`, and `channels` overrides the profile. Without inline fields it uses the profile's `[published]` and `[[channels]]`; if the profile has no `[published]` and the op supplies no complete inline definition, the op fails. Channel order is retained in output.

### `[power]`

```toml
[power]
cycle = ["/usr/local/bin/power-cycle", "target-a"]
```

`cycle` is executed as an argv list with no shell. The `power_cycle` op fails if the section or list is absent or empty, or if the command exits unsuccessfully. This executes a host command; only run profiles you trust.

### `[stops]`

```toml
[stops]
measure = { addr = 0x420094a2, cond = "$s0 == 20" }
infer = { addr = "&nn_infer" }
```

Each stop has a required `addr` and optional `cond`. `addr` is a number or symbol expression. `cond` is a GDB condition. Probe-rs rejects conditional stops and cannot resolve symbol expressions. Stop names are resolved when an operation runs, not by `elab check`.

## Path resolution

| Item | Resolved relative to |
|---|---|
| Experiment `device` | Directory containing the YAML file. |
| GDB/probe `elf` | Current working directory. |
| `--runs` | Current working directory. |
| Evidence directory | `<runs>/<name>-<epoch_ms>/`. |
| Attachments | `<run>/attachments/`. |
| OpenOCD `config` entries | Passed to OpenOCD; not resolved by elab. |

Use simple names without path separators for the experiment and attachment names.

## Complete example

The address and paths below are placeholders. Replace the address with a known writable SRAM byte on your own target, set a real ELF and device path, and configure `[image]` before relying on identity checks. Writes change target state.

`devices/example.toml` (the shipped template):

```toml
name = "example"
description = "GDB template: replace the checkpoint address for your firmware"
endian = "little"

[image]
# Configure the full ELF SHA-256 and file-backed code ranges before use.
# elf_sha256 = "<64-character SHA-256>"
# verify = [{ addr = 0x08000100, n = 16 }]

[stops]
# Placeholder address; this is not a ready-to-run target profile.
checkpoint = { addr = 0x08000100 }
```

`experiments/example.yaml`:

```yaml
name: example
device: ../devices/example.toml
transport:
  gdb:
    endpoint: "127.0.0.1:3333"
    elf: "firmware.elf"
parameters:
  address: { kind: address }
  value: { kind: u8, default: 1 }
measurements:
  byte:
    - { op: capture, name: current, expr: "*(unsigned char*)${address}" }
    - { op: attachment, name: bytes, at: "${address}", len: 1 }
phases:
  - name: baseline
    ops:
      - { op: halt }
      - { op: measure, name: byte }
  - name: mutation
    ops:
      - { op: write, id: edit, at: "${address}", kind: u8, value: "${value}" }
      - { op: measure, name: byte }
      - { op: compare, left: mutation.bytes, right: baseline.bytes, relation: not_equal }
  - name: recovery
    ops:
      - { op: restore, write: edit }
      - { op: measure, name: byte }
      - { op: compare, left: recovery.bytes, right: baseline.bytes }
      - { op: resume }
```

```bash
elab check experiments/example.yaml --set address=0x20000000
elab run experiments/example.yaml --set address=0x20000000 --set value=1
```

Choose a mutation value different from the baseline byte; otherwise the `not_equal` comparison correctly fails. This example tests memory access and byte restoration, not an effect on running firmware. It keeps the target halted until the final `resume`, and it leaves the target running after a successful run. With an empty `[image]`, no identity checks are performed.

## Evidence produced by a run

A run creates `runs/<name>-<epoch_ms>/` containing `events.jsonl`, `manifest.json`, and `attachments/` when an attachment operation is used. A successfully executed run's manifest contains the spec and profile hashes, supplied ELF hash, resolved parameters, captures, published rows, failures, attachments, `ok`, and the event count. Execution errors after evidence creation produce a failed manifest; setup errors can occur before the directory exists.

The files are editable and unsigned. `elab verify` checks recorded expectations, recomputes comparisons, and confirms the event count and manifest status; it does not rehash attachments, firmware, or configuration. See [CLI reference](cli.md) and [Operations](operations.md).
