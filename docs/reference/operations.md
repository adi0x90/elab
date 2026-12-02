# Operations reference

An experiment phase is an ordered list of operations. Every operation is a YAML mapping with an `op` tag:

```yaml
- { op: halt }
- { op: capture, name: pc, expr: "$pc" }
```

This page lists every operation the current implementation accepts, its important fields, and where it works. The YAML/TOML container shapes are in [Experiment schema](experiment-schema.md); the commands that execute them are in [CLI reference](cli.md).

Addresses and expressions in the examples are placeholders. Writes, resets, register writes, and power commands can change target state.

## Common conventions

| Topic | Behavior |
|---|---|
| Order | Operations run in the order written. `repeat` repeats the whole phase, not an individual op. |
| `${name}` | Substitutes a captured value or a published field (`x`, `count`, channel names). A GDB register such as `$sp` is not touched. Unknown names remain literal. |
| Parameters | `${parameter}` is replaced statically before execution, so parameters and captures should use different names. |
| Addresses | Decimal, `0x` hex, or a transport expression. The runner wraps non-numeric expressions as `(unsigned long)(expr)`. GDB resolves symbols and expressions; probe-rs accepts only numeric forms. |
| Stop names | `stop.at` and `published.stop` name an entry in the profile's `[stops]` table. Unknown names fail when the op executes. |
| Timeouts | `stop.timeout_ms` and `published.timeout_ms` call the transport's timeout setter. GDB honors the override for that op and the runner restores the configured value afterward; probe-rs does not implement the setter, so its constructor `timeout_ms` remains the bound. `watch` has no per-op timeout. `serial_expect` has its own `timeout_ms`. The GDB backend starts with a 10-second inactivity timeout, not an overall deadline; `transport.gdb.timeout_ms` is the value restored after an op-level override, not applied at attach. |
| Failures | `expect` and `compare` mismatches are recorded and execution continues. Other execution errors abort the run, attempt write restoration, and release an explicit halt. |

## Transport support

`GDB` means the default GDB/MI bundle; `probe` means a build with `--features probe`; `serial` means a serial-only experiment with no debug machine.

| Operation | GDB | probe-rs | serial-only | Notes |
|---|---|---|---|---|
| `measure` | core | core | core | Expanded before a transport is opened. |
| `restore` | yes | yes | no | Requires a prior named write. |
| `compare` | core | core | core | Reads recorded observations only. |
| `halt` | yes | yes | no | |
| `resume` | yes | yes | no | |
| `sleep` | host | host | host | Does not change target state. |
| `watch` | yes | no | no | One-shot hardware write watchpoint. |
| `backtrace` | yes | no | no | Raw GDB/MI stack response. |
| `stop` | yes | limited | no | Probe supports numeric addresses only and rejects conditions. |
| `capture` | yes | limited | no | Probe evaluates `$pc` and numeric literals only. |
| `write` | yes | yes | no | Scalar or bulk; readback checked. |
| `write_reg` | yes | no | no | GDB register expression. |
| `published` | yes | limited | no | Needs a stop and expression evaluation; probe conditions/symbols are unsupported. |
| `expect` | core | core | core | Uses the most recent published row. |
| `serial_expect` | with serial | with serial | yes | Needs a serial transport. |
| `serial_send` | with serial | with serial | yes | Needs a serial transport. |
| `serial_flush` | with serial | with serial | yes | Needs a serial transport. |
| `reset` | yes | yes | no | |
| `power_cycle` | host | host | host | Runs the profile's host argv. |
| `attachment` | yes | yes | no | Reads target memory. |
| `flash_read` | OpenOCD | no | no | Needs OpenOCD's telnet flash driver. |

A GDB or probe experiment may also configure a serial transport; the serial ops then work alongside the debug ops.

## Flow and host operations

### `measure`

```yaml
- { op: measure, name: sample }
```

Expands the named sequence from the top-level `measurements` map at that position. Nested measurements are allowed; recursive definitions and unknown names fail before hardware is opened. The expanded experiment is capped at 100,000 operations.

### `restore`

```yaml
- { op: restore, write: edit }
```

Writes the exact bytes saved by a named `write` back to the target and reads them back. The write ID must still be active. If a later write overlaps the range, restoring the older write is rejected; restore overlapping writes in reverse order. A successful restore removes the save from error rollback and frees the ID for reuse.

Restoration is a byte-level memory operation. It does not undo register writes, resets, power cycles, peripheral side effects, or firmware actions.

### `compare`

```yaml
- { op: compare, left: baseline.bytes, right: recovery.bytes }
- { op: compare, left: mutation.bytes, right: baseline.bytes, relation: not_equal }
- { op: compare, left: recovery.count, right: baseline.count, relation: greater }
- { op: compare, left: recovery.output, right: baseline.output, tolerance: 0.0001 }
```

| Field | Required | Default | Meaning |
|---|---|---|---|
| `left`, `right` | yes | — | Recorded observation references. |
| `relation` | no | `equal` | `equal`, `not_equal`, or `greater`. |
| `tolerance` | no | `0` | Absolute numeric tolerance; must be finite and nonnegative. |

References are `phase.name`. A repeated phase uses `snapshot[2].name`. Reusing a name within a phase requires `name#1`, `name#2`, ...; an unqualified ambiguous reference fails. Available names include captures, published `x`/`count`/channels, attachments, and named writes as `<id>.before` and `<id>.after`.

Bytes and text support exact `equal`/`not_equal` only; a nonzero tolerance or `greater` is an error. Numeric `greater` means the left-minus-right difference is positive and exceeds the tolerance. A comparison that fails, including missing or ambiguous references, is recorded as a failure and later phases still run. A successful comparison establishes a recorded relationship, not causality.

## Debug control and inspection

### `halt`

```yaml
- { op: halt }
```

Halts immediately without resetting or inserting a breakpoint. The runner remembers that an explicit halt happened and attempts to resume on an execution error, after restoring saved writes.

### `resume`

```yaml
- { op: resume }
```

Continues execution and returns when the transport acknowledges that the target is running. It does not wait for a later stop.

### `sleep`

```yaml
- { op: sleep, ms: 500 }
```

Waits on the host for `ms` milliseconds without changing target state. It does not resume a halted target.

### `watch`

```yaml
- { op: watch, expr: "nn_act[4]" }
```

GDB only. Halts to arm one hardware write watchpoint, resumes, waits for a value change, records the hit, and removes the watch. A store of the same value may not produce a reported stop. Software watchpoints and unrelated stops are rejected. Cleanup is also attempted after execution errors. The wait is bounded by GDB's output inactivity timeout, not an overall deadline; continuing output can extend it. Hardware watchpoints still change execution timing.

The event preserves the program counter, old and new values, and the raw GDB/MI stop record.

### `backtrace`

```yaml
- { op: backtrace }
```

GDB only. Records the raw `-stack-list-frames` response in the `backtrace` event.

### `stop`

```yaml
- { op: stop, at: checkpoint }
- { op: stop, at: measure, when: "$s0 == 20", timeout_ms: 15000 }
```

| Field | Required | Meaning |
|---|---|---|
| `at` | yes | Name in the profile's `[stops]`. |
| `when` | no | Condition expression; overrides the profile stop's `cond`. |
| `timeout_ms` | no | Per-op wait bound. Honored by GDB; probe-rs ignores it because it does not implement the timeout setter. |

Inserts a temporary hardware breakpoint, waits for the stop, verifies the program counter, and records it. GDB supports symbols and conditions. probe-rs accepts numeric stop addresses, rejects conditional stops, and cannot resolve symbol expressions.

### `capture`

```yaml
- { op: capture, name: pc, expr: "$pc" }
```

Evaluates the expression, records the value, and makes it available to later `${name}` substitutions. The capture is also an observation for `compare`. Reusing a name keeps every capture in output and evidence.

GDB accepts general expressions. probe-rs accepts `$pc`, `0x` hex integers, decimal integers, and decimal floats only.

### `write_reg`

```yaml
- { op: write_reg, name: "$a0", value: "0x1000" }
```

GDB only. Writes a CPU register from a GDB expression; `name` may include or omit the leading `$`. `${captured}` substitution applies to `value`. There is no readback check and register writes are not restored by error rollback.

## Memory and evidence operations

### `write`

```yaml
- { op: write, id: edit, at: "${address}", kind: u8, value: "${value}" }
- { op: write, at: "0x20000000", kind: u32, values: ["1", "2"] }
```

| Field | Required | Meaning |
|---|---|---|
| `id` | no | Names the write so `restore` can refer to it. |
| `at` | yes | Address or transport expression. |
| `kind` | yes | `f32`, `f64`, `i8`, `u8`, `u32`, or `i32`. |
| `value` | one of | Single scalar written as one `kind`-sized value. |
| `values` | one of | Nonempty list; each element is encoded with `kind` and concatenated into one block. |

Exactly one of `value` or `values` is required. The runner reads the original bytes, writes the new bytes, and checks the readback; a mismatch is an execution error. The original bytes are retained for `restore` or error rollback. The profile's `endian` setting controls multi-byte byte order. Use values within the selected type's range: integer conversions narrow or saturate rather than rejecting every out-of-range value. A named ID cannot be reused until it is restored. Named writes also record `<id>.before` and `<id>.after` observations.

The `ops` text advertises `u8`/`u32` for `values`, but the implementation encodes each bulk element with any supported `kind`.

### `attachment`

```yaml
- { op: attachment, name: words, at: "0x20000000", len: 24 }
```

Reads `len` bytes from target memory and writes them to `<run>/attachments/<name>.bin`. Reusing a name creates `name-2.bin`, `name-3.bin`, and so on. The event records the path, address, length, and SHA-256; attachments of 256 bytes or less also carry a hex dump. The bytes become a `Bytes` observation for `compare`.

### `flash_read`

```yaml
- { op: flash_read, name: flash, offset: "0x0", len: 4096 }
```

GDB transport only. Reads raw flash through OpenOCD's `flash read_bank 0` protocol rather than memory-mapped access, so it works when the CPU is halted with the cache off. It uses the configured OpenOCD telnet endpoint, or `127.0.0.1:4444` when `transport.openocd` is absent. Remote OpenOCD dumps are copied back with `scp`. The command assumes bank 0 is the target's main flash and clears its temporary file. The result is recorded like a memory `attachment`, with `source: flash`.

## Published samples and expectations

### `published`

```yaml
- { op: published, stop: measure, match: "20", tol: 1e-4, tries: 30 }
- { op: published, stop: measure, match: "20",
    x: "stats.input", count: "stats.count",
    channels: [{ name: "output", value: "stats.output" }] }
```

Runs to the named stop until the sample's `x` matches `match` within `tol`. On a match it reads `count` and every channel, records a published row, and exposes those values to later `${name}` substitutions and observations.

| Field | Required | Default | Meaning |
|---|---|---|---|
| `stop` | yes | — | Profile stop name used for each try. |
| `match` | yes | — | Expression evaluated to the desired `x`. |
| `tol` | no | `1e-4` | Absolute match tolerance. |
| `tries` | no | `30` | Maximum number of stops before failing. |
| `timeout_ms` | no | transport | Per-stop wait bound. Honored by GDB; probe-rs ignores it. |
| `x`, `count`, `channels` | all or none | profile | Inline sample definition. All three must be present and channels nonempty. |

Without inline fields, the profile's `[published]` (`x`, `count`) and `[[channels]]` entries are used. A profile with no `[published]` and no complete inline definition fails the op. Matching does not enforce counter freshness; each try inserts a stop and may catch an older sample.

### `expect`

```yaml
- { op: expect, fields: { output: 1.25, count: 20 } }
```

Compares fields of the most recent published row, using absolute tolerance `1e-6`. Field names are `x`, `count`, or a channel name. The row may belong to an earlier phase if no newer row exists. Without any published row, or with an unknown field, the op is an execution error; a mismatch is recorded as a failure and execution continues.

## Serial operations

These require `transport.serial`. They can be used alongside GDB or probe-rs, or in a serial-only experiment with no debug machine.

### `serial_expect`

```yaml
- { op: serial_expect, pattern: "READY", timeout_ms: 8000 }
```

Waits for a literal UTF-8 substring, consumes input through the end of the match, and retains trailing bytes for the next expectation. `timeout_ms` defaults to `5000`. An empty pattern is rejected. Buffered output can predate a reset or write, so a match alone does not establish causality. The receive buffer has no size limit.

### `serial_send`

```yaml
- { op: serial_send, text: "go\n" }
```

Writes the text exactly as given and flushes the port. No newline is added automatically.

### `serial_flush`

```yaml
- { op: serial_flush }
```

Discards buffered serial input not yet consumed by `serial_expect`, including bytes already delivered by the OS driver. A `reset` operation also flushes serial input automatically.

## Target power and reset

### `reset`

```yaml
- { op: reset }
- { op: reset, halt: true }
```

Resets through the debug transport. `halt` defaults to `false`. GDB uses OpenOCD-style `monitor reset halt` or `monitor reset run`; probe-rs uses reset or reset-and-halt. If a serial transport is open, buffered input is discarded after the reset.

### `power_cycle`

```yaml
- { op: power_cycle }
```

Executes the profile's `[power].cycle` argv directly, with no shell. The op fails if the profile has no cycle command, the list is empty, or the command exits unsuccessfully. This is a host-side action; it does not itself reattach or reset the debug session.

## Error and rollback behavior

- An `expect` or `compare` mismatch is evidence of a failed expectation, not a transport failure. Later phases, including explicit recovery, still run.
- Any other execution error aborts the run. Saved memory writes are restored newest-first with readback checks, then a target explicitly halted by `halt` is resumed. Cleanup failures are appended to the original error.
- Restoration is best effort and cannot undo peripheral effects, registers, resets, power cycles, or firmware actions. Successfully restored writes are removed from rollback, so a later error does not reapply them.
- A successful run leaves the target in the state produced by the final operation. Add `resume` when the target should keep running.
- Setup and image-check failures can occur before a run directory is created. Execution failures after evidence creation produce a failed manifest.

See [CLI reference](cli.md) for how failures map to exit codes and evidence, and [Experiment schema](experiment-schema.md) for the surrounding YAML and TOML.
