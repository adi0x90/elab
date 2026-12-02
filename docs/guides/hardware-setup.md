# Hardware Setup

An experiment names one device profile and one or more transports. The profile
describes the target; the experiment's `transport:` block decides how `elab`
talks to it.

The checked-in files under `devices/` and `experiments/` are templates. They do
not include firmware and do not establish compatibility with a particular board.
Every address, path, port, and hash below is a placeholder until you replace it.

## Device profiles

A device profile is TOML with a name, optional endianness, image checks, and the
named stops that experiments refer to:

```toml
name = "example"
endian = "little"

[image]
# elf_sha256 = "<64-character SHA-256>"
# verify = [{ addr = 0x08000100, n = 16 }]

[stops]
checkpoint = { addr = 0x08000100 }
```

- `name` is what `elab devices DIR` prints. It does not have to match the file
  name.
- `endian` controls byte order for typed writes; it defaults to little.
- A stop's `addr` is a number or a symbol expression resolved through the debug
  transport, such as `&nn_infer` in `devices/esp32c6-jtag-l04.toml`. Symbol
  forms survive firmware rebuilds; numeric forms do not.
- `cond` is an optional condition for the stop. It is unsupported by probe-rs.
- An experiment's `at:` must name a stop from the profile. An unknown name fails
  with `unknown stop '<name>'`.

`devices/serial.toml` is the serial-only baseline: empty `[image]` and `[stops]`
sections. A profile may also carry `[published]`, `[[channels]]`, and `[power]`
sections; [Device profiles](../index.html#device-profiles) describes those.

## Image checks

The `[image]` section can verify three things before phases execute:

- `elf_sha256`: the full SHA-256 of the ELF you attach.
- `verify`: live-memory ranges compared byte-for-byte with the ELF. Put these
  inside file-backed code segments; zero-filled memory is not a suitable code
  range.
- `model`: a memory region plus its expected SHA-256.

The checks are optional and only as strong as the profile. An empty `[image]`
skips identity verification entirely. A serial-only experiment never performs
image checks. A probe experiment performs them only when its transport supplies
an ELF.

Debug runs perform the configured checks after attaching and before the first
phase. Failures stop the run with messages such as:

```text
ELF digest <got> != <want> (wrong image or file)
live memory at 0x<addr> does not match the ELF (wrong image?)
model digest <got> != <want> (model changed)
```

These checks establish the image at attach time; they do not prevent the target
from changing later.

To fill in `elf_sha256` from the experiment's transport ELF:

```sh
elab stamp experiments/capture.yaml
```

This rewrites the profile as canonical TOML, so comments and hand formatting are
not preserved. Review the diff before using it.

## GDB transport

```yaml
transport:
  gdb:
    endpoint: "127.0.0.1:3333"
    elf: "firmware.elf"
    timeout_ms: 10000
```

- `endpoint` is the GDB server address used when no `transport.openocd` block is
  configured.
- `elf` is relative to the directory where you invoke `elab`, and it is passed
  to GDB when the session starts.
- `timeout_ms` is the value restored after a per-operation `timeout_ms`
  override; it defaults to 10000. The GDB backend itself starts with a fixed
  10-second inactivity timeout and does not apply this field at attach, so
  initial waits use 10 seconds regardless of the configured value. Individual
  operations that accept `timeout_ms` can override the transport value for that
  operation.

The GDB backend uses temporary hardware breakpoints and sends
`monitor halt`/`monitor reset` for halt and reset. Choose a GDB executable that
understands your target; the default is `gdb-multiarch` and `ELAB_GDB` overrides
it (see [Installation](../getting-started/installation.md#choose-the-gdb-executable)).

## OpenOCD lifecycle

Add a `transport.openocd` block when `elab` should verify or manage the debug
server:

```yaml
transport:
  gdb:
    endpoint: "127.0.0.1:3333"
    elf: "firmware.elf"
  openocd:
    config: ["board/stm32f4x.cfg"]
    start: true
    gdb_port: 3333
    telnet_port: 4444
    # host: "192.168.1.10"
    # user: "user"
```

- `gdb_port` and `telnet_port` default to 3333 and 4444.
- `config` entries that do not begin with `-` are passed to OpenOCD with `-f`;
  entries beginning with `-` are passed verbatim. Point this at a real board or
  target config for your hardware.
- `start: true` lets `elab` launch OpenOCD locally, or over SSH when `host` is
  set, and stop only the instance it started. With `start: false`, `elab` only
  verifies that a server is already reachable.
- When an OpenOCD is already listening on `gdb_port` and its telnet port answers
  with the OpenOCD banner, `elab` reuses it and leaves it running.
- For a remote host, `elab` reaches OpenOCD over SSH and tunnels the GDB and
  telnet ports back to local ports. With `start: true`, it can also launch the
  remote server.
- With an `openocd` block, `elab` connects GDB to the managed local endpoint,
  not directly to `endpoint`.

If nothing is listening and `start` is false, the run fails with a message that
names the port and prints the OpenOCD command implied by `config`. If the ports
never open, check that the config names a present probe, that USB is not held by
another process, and run OpenOCD yourself to see its diagnostics. If a port is
occupied by something that does not speak OpenOCD, `elab` refuses to use it.

## Serial transport

```yaml
transport:
  serial:
    port: "/dev/ttyUSB0"
    baud: 115200
```

Use a serial-only profile such as `devices/serial.toml` when the experiment has
no debug transport. Serial is opened before the debug transport and `elab`
waits 1.5 seconds before attaching GDB, because some USB debug adapters reset
the target when their serial port opens.

`serial_expect` reads until a literal UTF-8 pattern matches, consumes through the
match, and retains the suffix for later expectations. Add `serial_flush` when
bytes that predate a reset or write should be discarded. A match alone does not
establish that the output happened after a particular operation.

## Probe-rs transport

Probe-rs support is optional and experimental. Build `elab` with `--features
probe`, then:

```yaml
transport:
  probe:
    chip: "esp32c6"
    # elf: "firmware.elf"
    # timeout_ms: 5000
```

- `chip` is a probe-rs target name.
- `elf` is optional. Supply it if you want the profile's image checks.
- `timeout_ms` bounds halt, wait, reset, and related probe operations; it
  defaults to 5000.

The probe backend attaches to core zero and supports halt, resume, reset,
numeric addresses, memory access, and `$pc`. It does not support symbols,
register expressions other than `$pc`, conditional stops, `flash_read`, or
hardware watchpoints and backtraces. Target and probe support depend on the
pinned probe-rs version. When you need symbols, conditional stops, flash reads,
or watchpoints, use the GDB transport.

## Before a hardware run

- Replace every placeholder address, port, path, hash, and command.
- Confirm the serial device and debug interface are available and not held by
  another program.
- Run only specifications and profiles you trust. GDB expressions can modify
  the target, memory writes change target state, and `[power] cycle` executes a
  local command. Files are not sandboxed.
- Prefer `elab check` to validate files before opening hardware, then inspect
  the printed evidence directory after each run.

See [Troubleshooting](troubleshooting.md) for failure messages, and
[Target state and limitations](../index.html#target-state-and-limitations) for
the canonical caveats.
