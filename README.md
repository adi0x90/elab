# elab

`elab` runs YAML experiments against embedded targets through GDB/MI and UART, then saves the results as JSONL. It keeps one debug session open across phases so captures, memory writes, and observations belong to the same experiment.

Use it to repeat a debugging procedure, compare baseline and modified behavior, or collect memory snapshots alongside serial output. The optional probe-rs backend supports a smaller set of operations.

**[Read the full documentation](https://adi0x90.github.io/elab/)** for installation, hardware setup, examples, and the CLI/operation reference.

## Install

You need Rust and Cargo to build the tool. Hardware experiments also need a compatible GDB executable, a running debug server such as OpenOCD, and access to the target's debug interface or serial port.

From crates.io:

```sh
cargo install elab
```

From a checkout:

```sh
git clone https://github.com/adi0x90/elab.git
cd elab
cargo build --locked --release -p elab
cargo install --locked --path crates/elab-cli
```

The build produces `target/release/elab`. Installation puts `elab` in Cargo's binary directory, which must be on your `PATH`.

For GDB experiments, the default executable is `gdb-multiarch`. Set `ELAB_GDB` to a different executable if needed. The GDB backend uses hardware breakpoints and OpenOCD-style `monitor halt` and `monitor reset` commands; other servers may need adaptation.

To build with the experimental probe-rs backend:

```sh
cargo build --locked --release -p elab --features probe
```

## Commands

```text
elab run <SPEC> [--runs DIR]   execute phases and save evidence
elab verify <RUN_DIR>         check recorded expectations without hardware
elab devices <DIR>            list TOML device profiles
elab ops                     show the operation and profile reference
elab <COMMAND> --help         show command help
```

The files in `devices/` and `experiments/` are templates. They do not include firmware or establish compatibility with a particular board. Edit the serial port, ELF path, addresses, and expressions for your target before running them.

```sh
elab devices devices
# After adapting the template to your target:
elab run experiments/capture.yaml
# Use the directory printed by the run command:
elab verify runs/capture-<timestamp>
```

The `device` path is relative to the YAML file. ELF paths are relative to the directory where you run `elab`. Evidence goes under `runs/` in that directory unless you pass `--runs`.

## Device profiles

A TOML profile names the target's stops and defines optional image checks. The following addresses are placeholders:

```toml
name = "example"
endian = "little"

[image]
# Set elf_sha256 to the full SHA-256 of your ELF.
# Add verify entries at code addresses to compare live memory with the ELF.
# elf_sha256 = "<64-character SHA-256>"
# verify = [{ addr = 0x08000100, n = 16 }]

[stops]
checkpoint = { addr = 0x08000100 }
```

A debug experiment checks the configured ELF hash, code ranges, and optional model hash before executing its phases. These checks are optional: an empty `[image]` section does not verify target identity. A serial-only experiment does not perform image checks. Probe experiments perform them only when an ELF is supplied.

For sampled outputs, add a `[published]` section with `x` and `count` expressions, plus one `[[channels]]` entry per measured value. See `elab ops` and [DESIGN.md](DESIGN.md).

## Experiments

```yaml
name: capture
device: ../devices/example.toml
transport:
  # Optional: elab manages the OpenOCD server itself.
  openocd:
    config: ["board/stm32f4x.cfg"]   # config passed to openocd
    start: true                      # start openocd if not already running
    # host: "192.168.1.10"           # run openocd over ssh on a remote host
    # user: "user"
    # gdb_port: 3333
    # telnet_port: 4444
  gdb:
    endpoint: "127.0.0.1:3333"
    elf: "firmware.elf"
phases:
  - name: baseline
    ops:
      - { op: stop, at: checkpoint }
      - { op: capture, name: pc, expr: "$pc" }
```

Operations run in order. `${name}` substitutes a captured value into an expression; GDB registers such as `$sp` remain unchanged. Stop names come from the device profile. Memory operations can use numeric addresses or GDB expressions.

On completion, `elab run` prints each capture's phase, name, and value directly in the terminal. Reusing a capture name keeps every observation in the output, so before/after readings remain visible. The same readings are retained in `events.jsonl` and the manifest. Experiments using `published` also print their sample/channel table.

| Operation | Purpose |
|---|---|
| `halt` | Halt immediately without resetting or inserting a breakpoint. |
| `resume` | Continue and return when the debug transport acknowledges running. |
| `sleep` | Wait `ms` milliseconds on the host without changing target state. |
| `watch` | Wait for one hardware write-watchpoint value change, record the stop, and remove the watch. |
| `backtrace` | Record the current stack as the original GDB/MI response. |
| `stop` | Run to a named hardware breakpoint and check the program counter. |
| `capture` | Evaluate an expression and save its value. |
| `write` | Save the old bytes, write a typed value, and check the readback. |
| `write_reg` | Write a CPU register from a GDB expression (for example a function argument at its entry breakpoint). |
| `published` | Find a matching sample at a named stop and capture its channels. |
| `expect` | Compare fields from the latest published row with expected numbers. |
| `serial_expect` | Wait for a literal substring in serial output. |
| `serial_send` | Send text over the serial connection. |
| `serial_flush` | Discard buffered serial input not yet consumed by `serial_expect`. |
| `reset` | Reset the target, optionally leaving it halted. |
| `power_cycle` | Execute the device profile's `[power] cycle` argument list. |
| `attachment` | Save a memory range as a binary file with a recorded SHA-256. |
| `flash_read` | Read raw flash through the debug server's flash driver (works even with cache off). |

### Timed memory snapshots

Use a phase's positive `repeat` count to sample in one debug session. Omit it
for the existing one-pass behavior. This example assumes a profile and ELF for
your target; replace the address with the memory range you want to inspect:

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

`halt` waits until the core has stopped. `resume` returns while it runs, so the
following `sleep` gives the firmware 500 ms of running time. Debugger overhead
adds to the interval between snapshots; this is not precise periodic sampling.
The last iteration also resumes and sleeps. `sleep` alone does not resume a
halted target. GDB and probe-rs support halt/resume; serial-only runs reject them.

Captures and events use `sample[1]` through `sample[8]`. Repeated attachment
names retain every file (`words.bin`, `words-2.bin`, ...), with the chosen name
in the manifest and path in the event record. On an execution error after an
explicit `halt`, the runner attempts to resume after restoring saved writes;
a failed resume is reported with the original error. Successful runs follow
the final operation, so include `resume` to leave the target running.

### Reusing an experiment

Declare typed inputs once and override them without editing YAML:

```yaml
parameters:
  address: { kind: address }
  value: { kind: u8, default: 0 }
measurements:
  sample:
    - { op: capture, name: candidate, expr: "*(unsigned char*)${address}" }
    - { op: attachment, name: bytes, at: "${address}", len: 1 }
```

```bash
elab check experiments/ram-compare.yaml --set address=0x20000000 --set value=1
elab run experiments/ram-compare.yaml --set address=0x20000000 --set value=1
```

Replace that illustrative address with a known writable SRAM location on your
own target and configure the ELF, connection, and image checks first. The
[complete example](https://github.com/adi0x90/elab/blob/main/experiments/ram-compare.yaml) holds the CPU halted through
baseline, same-value store, mutation, and recovery. It resumes only after
restoration. Choose a mutation value different from the baseline; otherwise the
`not_equal` comparison correctly fails. This example tests memory access and
restoration, not an effect on running firmware.

Parameter kinds are `address`, `u8`, `u32`, `u64`, `i8`, `i32`, `i64`, `f32`, and
`f64`. Addresses and unsigned integers accept decimal or `0x` hex. Values must
be finite and within range. A missing default makes the parameter required.
Unknown, repeated, missing, and invalid overrides fail before any transport is
opened. `check` accepts the same overrides as `run`. Resolved values are saved
in the run evidence. Parameter substitution is static; use different names for
parameters and runtime captures. Existing `${capture}` substitutions still work.

Invoke a measurement with `{ op: measure, name: sample }`. It expands in place
into its ordered operations; nested measurements are supported, recursive ones
are rejected. Every stop and resume remains explicit. Reuse does not make
observations taken at different stops simultaneous. Existing phases and
`repeat` work unchanged.

Give a memory write an optional ID, then restore its exact saved bytes:

```yaml
- { op: write, id: edit, at: "${address}", kind: u8, value: "${value}" }
- { op: measure, name: sample }
- { op: restore, write: edit }
```

Restoration reads the bytes back and reports a mismatch. A write ID remains
active until restored; it can then be reused, including in repeated phases.
Overlapping writes must be restored in reverse order. Successfully restored
writes are removed from error rollback so a later error cannot reapply them.
Error rollback remains best effort, but write/readback failures are now surfaced.
Restoration is a memory operation, not an undo for register side effects, resets,
or firmware actions. Choose a valid restoration point and verify behavior
separately when the target runs between observations.

### Comparing observations and exporting results

`compare` references recorded values rather than evaluating target expressions:

```yaml
- { op: compare, left: mutation.bytes, right: baseline.bytes, relation: not_equal }
- { op: compare, left: recovery.output, right: baseline.output, tolerance: 0.0001 }
- { op: compare, left: recovery.count, right: baseline.count, relation: greater }
```

References are `phase.name`. Captures, published fields (`x`, `count`, and channel
names), attachments, and named writes (`phase.id.before` / `phase.id.after`) are
available. If the same name is observed more than once within a phase, select
an occurrence with `phase.name#1`, `#2`, etc. Repeated phase names include their
iteration: `snapshot[2].value`. Unqualified ambiguous references fail rather
than silently selecting the latest value.

Relations are `equal` (default), `not_equal`, and `greater`. Numeric tolerance
is absolute and defaults to zero: equality means the difference is at most the
tolerance, inequality means it exceeds it, and greater requires a positive
difference exceeding it. Bytes and text support exact equality/inequality only.
Nonfinite values, missing observations, and incompatible types fail comparison.
A failed comparison records a failure and continues, so the explicit recovery
phase still runs. A comparison establishes an observed relationship, not its
cause. A greater counter alone does not establish that several channels belong
to the same sample; capture and compare their counters where that matters.

```bash
elab report runs/ram-compare-<timestamp>
elab report runs/ram-compare-<timestamp> --format markdown > comparison.md
elab verify runs/ram-compare-<timestamp>
```

Reports align observations by phase, preserve repeated values, show numeric
deltas relative to the first phase, and mark absent cells `missing`. Long values
are shortened only for display; complete values remain in evidence. Runs with
comparisons also print this table automatically. `report` renders the saved
status; `verify` independently recomputes comparison outcomes from preceding
recorded observations as well as checking the existing expectations. This is
consistency checking of editable evidence, not attestation of target behavior.
Older runs without observation records can still be verified; the new comparison
report cannot reconstruct their missing observation metadata.

### OpenOCD lifecycle management

When `transport.openocd` is configured, `elab` handles the debug server for you:

- **Detects an existing instance** by listening on the configured `gdb_port`/`telnet_port`.
- **Starts OpenOCD locally or over SSH** (via `host`/`user`) if `start: true` and no instance is running.
- **Raw flash access**: supports the `flash_read` operation using OpenOCD's `flash read_bank` via telnet, allowing flash dumps even when the CPU is halted with the cache off.

Writes support `f32`, `f64`, `i8`, `u8`, `u32`, and `i32`. The profile's `endian` setting controls byte order. Use values within the selected type's range; integer conversions currently narrow or saturate rather than rejecting every out-of-range value.

## Watching values and backtraces

The GDB backend supports one-shot hardware write watchpoints:

```yaml
- { op: watch, expr: "nn_act[4]" }
- { op: capture, name: index, expr: "$a4" }
- { op: backtrace }
```

`watch` halts to arm the watch, resumes execution, and returns halted at a
GDB-reported value change. A store of the same value may not produce a reported
stop. The watch is removed before the next operation. Cleanup is also attempted
after execution errors, including GDB timeouts, and cleanup failures are
reported. Software watchpoints and unrelated stops are rejected. Like `stop`,
`watch` uses the GDB backend's output inactivity timeout (10 seconds by default).
This is not an overall deadline: continuing GDB output can extend the wait.
Use an external timeout for an overall limit and check debugger state after
interruption.

For a fixed array, use a GDB expression such as
`*(unsigned char (*)[16]) &nn_act[0]`. Prefer fixed global locations; a local
expression may go out of scope. A watch event preserves the PC, old/new values,
and raw GDB/MI stop record. `backtrace` preserves the raw `-stack-list-frames`
response. Other transports report these operations as unsupported.

A debug reset flushes GDB's register cache before subsequent observations.
These operations observe the firmware's own writes; they do not write the
watched application data. Hardware watchpoints still change execution timing.

## Recorded results

Each run creates a directory containing:

```text
runs/<name>-<timestamp>/
  events.jsonl
  manifest.json
  attachments/    # when an attachment operation is used
```

Events record phases, stops, captures, writes, observations, and expectations. Successful execution writes a manifest with the experiment and device profile hashes, any supplied ELF hash, published rows, and assertion failures. Execution errors after evidence creation produce a failed manifest with the error message; setup errors can occur before a run directory exists.

`elab verify` recomputes numeric expectations using the same absolute tolerance as the runner (`1e-6`), checks recorded expectation flags and event count, and requires the manifest's `ok` field to be true. It does not authenticate the record or rehash attachments, firmware, or source configuration. Treat it as a consistency check, not proof that the hardware behaved as recorded.

## Target state and limitations

Run only specifications and profiles you trust. GDB expressions can modify the target, and `[power] cycle` executes a local command. Profiles and specifications are not sandboxed. Use simple names without path separators for experiments and attachments.

On an execution error, the runner attempts to restore saved writes in reverse order. Restoration is best effort; write and readback failures during restoration are reported. Assertion failures are recorded while later phases continue, allowing an explicit recovery phase to run. Successful execution leaves the target in the state set by the final phase. Include recovery operations when you need them; resets, power cycles, peripheral writes, and external effects are not reversible through a byte restore.

The CLI attempts to detach after phase execution. Setup failures and interrupted processes can leave debug state behind, and GDB waits have no overall deadline. Check the target and debug server after an interrupted run.

When serial is configured, the CLI opens it before the debug transport and waits 1.5 seconds. Some USB debug adapters reset the target when their serial port opens. `serial_expect` consumes output through each match and retains trailing bytes for the next expectation; buffered output can predate a later reset or write, so a match alone does not establish causality.

The probe-rs backend is experimental. It accepts numeric expressions and `$pc`, but not symbols, register expressions other than `$pc`, or conditional stops. Target and probe support depend on the pinned probe-rs version. The project does not include a flash-programming command, trace capture, or RTT support. No physical target is validated by the software tests below.

## Development

```sh
cargo test --locked -p elab -p elab-core -p elab-gdb -p elab-serial
cargo check --locked -p elab --features probe
cargo fmt --all --check
```

Tests cover value encoding, substitutions, mock target execution, write restoration, evidence verification, and serial matching through a local pseudo-terminal on Unix. They do not exercise a physical debug probe.

The workspace contains `elab-core` (profiles, experiments, evidence), `elab-gdb` (GDB/MI), `elab-serial` (UART), `elab-probe` (probe-rs), and `elab-cli` (commands).

## Citation

If you use `elab` in your work, please cite it:

```bibtex
@software{gupta2026elab,
  author  = {Gupta, Aditya},
  title   = {elab: Phased experiments against embedded targets},
  year    = {2026},
  version = {0.1.1},
  doi     = {10.5281/zenodo.24107059},
  url     = {https://github.com/adi0x90/elab},
  note    = {Attify}
}
```

The repository includes a [CITATION.cff](https://github.com/adi0x90/elab/blob/main/CITATION.cff); GitHub renders a **Cite this repository** button from it. The archived release has DOI [10.5281/zenodo.24107059](https://doi.org/10.5281/zenodo.24107059).

## License

[MIT](https://github.com/adi0x90/elab/blob/main/LICENSE).
