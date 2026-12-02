# Troubleshooting

Most failures happen before the first phase: a missing tool, an unreachable
server, an unavailable serial device, or a profile that still contains
placeholders. Start with the file checks, which need no hardware:

```sh
elab check experiments/capture.yaml
elab devices devices
elab ops
```

`check` validates the experiment, profile, parameters, and the transport ELF
path. It does not test connections or the target.

## GDB cannot start or connects to the wrong target

If the run reports `cannot start gdb: <error>`, the executable named by
`ELAB_GDB` (or the default `gdb-multiarch`) could not be launched. Fix the
variable or install the executable:

```sh
export ELAB_GDB=/path/to/gdb-multiarch
```

`ELAB_GDB` must name an executable, not a command line with arguments. The GDB
must match the target architecture and support the MI interface; the backend
also expects hardware breakpoints and OpenOCD-style `monitor halt` and
`monitor reset`.

If GDB starts but cannot connect, confirm that the `transport.gdb.endpoint`
address has a GDB server listening. When `transport.openocd` is configured,
`elab` connects to the managed server instead of using `endpoint` directly; see
the OpenOCD section below.

## Serial port cannot be opened

Serial open failures are reported as:

```text
elab: serial: open <port>: <error>
```

- **Permission denied** — the user running `elab` cannot open the device. Fix
  ownership, group membership, or udev rules for your system, then reconnect the
  adapter.
- **Device or resource busy** — another program holds the port. Close terminal
  programs, monitors, and debuggers using it. On systems with `lsof`, inspect the
  holder with `lsof <port>`.
- **No such file or directory** — the port path is wrong or the adapter is not
  enumerated. Check the device name and reconnect it.

For a serial experiment, also confirm the configured baud rate. The port can
open successfully at the wrong rate while the expected text never arrives, so
`serial_expect` times out because its literal pattern never appears.

Remember that serial is opened before the debug transport and `elab` waits 1.5
seconds before attaching GDB. Some USB debug adapters reset the target when
their serial port opens.

## OpenOCD will not start or cannot be reached

With `start: false`, no server listening produces a message naming the port and
the command implied by `config`:

```text
no OpenOCD listening on port 3333; ...
```

Start OpenOCD yourself or set `start: true`. With `start: true`, `elab` launches
OpenOCD locally or over SSH, waits for both ports, and stops only the instance it
started.

Other failure modes:

- **A port is listening but is not OpenOCD** — the message says another process
  may be bound there. Choose free `gdb_port`/`telnet_port` values or stop the
  other process.
- **The ports never open** — `elab` reports that OpenOCD started but the ports
  stayed closed. Check that the `config` files match the connected board, that
  the probe is present, and that USB is not held elsewhere. Run the same OpenOCD
  command in a terminal to see its diagnostics.
- **An old server is reused** — an existing OpenOCD on `gdb_port` whose telnet
  port answers with the OpenOCD banner is left alone. If you changed `config` or
  hardware, stop that instance; a managed `elab` run will not restart a server it
  did not spawn.
- **Remote host failures** — SSH access, the remote OpenOCD command, and port
  forwarding must all work. The remote log named by the error is on that host.

## Image or ELF mismatches

These errors mean the files and the target do not describe the same firmware:

```text
ELF digest <got> != <want> (wrong image or file)
live memory at 0x<addr> does not match the ELF (wrong image?)
model digest <got> != <want> (model changed)
cannot parse ELF: <error>
```

- `ELF digest` — the local ELF's SHA-256 differs from `image.elf_sha256`. Use the
  ELF that was actually programmed, or update the profile hash.
- `live memory` — a configured `image.verify` range does not match the ELF.
  Confirm the range is file-backed code, not zero-filled memory, and that the
  address and target image are correct.
- `model digest` — the configured model region changed. Verify the region,
  length, and expected hash.
- `cannot parse ELF` — the path points at a file that is not a readable ELF.

An empty `[image]` section deliberately skips these checks. That is not an error,
but it also means no identity verification happened. See
[Image checks](hardware-setup.md#image-checks).

`elab check` separately reports an ELF path that does not exist. Both paths obey
the same rule: the `elf` is relative to the directory where you invoke `elab`,
while the `device` profile path is relative to the YAML file.

## Placeholder addresses, ports, and stops

The checked-in experiments and profiles are templates. Common consequences:

- **Unknown stop** — `unknown stop '<name>'` means the experiment's `at:` does
  not match any `[stops]` entry in the loaded device profile.
- **A stop is never reached** — `devices/example.toml` uses the placeholder
  address `0x08000100`. If your firmware never executes there, the stop waits
  until it times out. Replace it with a real file-backed code address.
- **Serial pattern never seen** — `experiments/serial-ready.yaml` uses
  `/dev/ttyUSB0`, 115200 baud, and the literal `READY`. Change all three to match
  your board and firmware.
- **OpenOCD config not for your board** — the sample `board/...cfg` name is
  illustrative. A mismatched config can fail to find the probe or leave the
  ports closed.
- **Wrong firmware or address in a write** — writes save and verify readback,
  but they still change target state. Use a known writable location and choose a
  mutation value different from the baseline in comparison experiments.

Do not run a template until its target-state effects are understood. Profiles
and specifications are trusted input: GDB expressions can modify the target, and
`[power] cycle` executes a local command.

## GDB waits time out

GDB/MI waits are bounded by inactivity, not by an overall experiment deadline.
The GDB backend starts with a fixed 10-second inactivity timeout and does not
apply `transport.gdb.timeout_ms` at attach: that field is only restored after an
operation supplies its own `timeout_ms`, so initial waits always use 10 seconds.
Some operations accept their own `timeout_ms`. Continuing GDB output can extend
the wait, so a slow or noisy target may exceed the nominal value.

An interrupted run can leave debug state behind. `elab` attempts to detach after
phase execution, but setup failures and externally interrupted processes can
skip that. Check the target and debug server after interrupting a run, and use an
external timeout when you need a hard overall limit. See
[Watching values and backtraces](../index.html#watching-values-and-backtraces).

## Probe-rs operations are unsupported

A build without the feature reports:

```text
this build has no probe support; rebuild with --features probe
```

Build or install with `--features probe` as shown in
[Installation](../getting-started/installation.md#build-probe-rs-support).

Even with probe support, the backend is experimental and limited:

- Expressions must be `$pc`, a decimal number, or a `0x` number. Symbols and
  other register expressions fail with `probe backend cannot evaluate ...`.
- Conditional stops fail with
  `probe backend does not support conditional stops yet`.
- `flash_read`, hardware watchpoints, and `backtrace` are unsupported.
- The backend attaches to core zero, and target support depends on the pinned
  probe-rs version.

Use the GDB transport when you need symbols, conditional stops, flash reads, or
watchpoints.

## Verification fails

`elab verify` fails when recorded expectations no longer recompute, when a
comparison does not hold, when the manifest event count differs from
`events.jsonl`, or when the manifest does not report `ok: true`. It prints the
failing record when one is available:

```text
FAIL <event json>
manifest ok=<status> expects=<n> comparisons=<n> failed=<n>
```

Evidence is editable and unsigned. A failure can mean the target did not behave
as expected, or that the evidence was changed after the run. Verification is a
consistency check, not attestation of hardware behavior.

## Related

- [Installation](../getting-started/installation.md)
- [First Experiment](../getting-started/first-experiment.md)
- [Hardware Setup](hardware-setup.md)
- [Execution & Evidence](../concepts/execution-and-evidence.md)
