# Capture

`experiments/capture.yaml` is the smallest useful debug experiment: run to a
named stop, read the program counter, and keep the result as evidence. It
exercises the same session, stop, capture, and event path that larger
experiments build on.

## Before you run it

The checked-in files are templates, not a validated target setup:

- `firmware.elf` is referenced by name but is not shipped. Build or supply an
  ELF for your target.
- `checkpoint` is `0x08000100` in `devices/example.toml`. That address is a
  placeholder and is not correct for every board.
- The GDB endpoint `127.0.0.1:3333` must have a compatible debug server
  listening, such as OpenOCD, and `gdb-multiarch` (or `ELAB_GDB`) must be
  installed.
- The profile's `[image]` section is empty, so this template performs no ELF or
  live-memory identity check. Fill it in before trusting a run against an
  unknown target.

Adapt the ELF path, endpoint, and checkpoint address first. Hardware operations
can change target state; do not run a template against a board whose state you
cannot afford to disturb.

## The experiment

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

What each part does:

- `device` is resolved relative to the YAML file, so this points at
  `devices/example.toml`. The `elf` path is relative to the directory where you
  invoke `elab`, not to the YAML.
- `phases:` is an ordered list. `baseline` is only a label; this experiment has
  one phase, and stops and resumes stay explicit.
- `stop` runs to the device profile's `checkpoint` breakpoint and records the
  program counter. The stop address comes from the profile, not the experiment.
- `capture` evaluates `$pc` and saves it under the name `pc`. It also records a
  scalar observation that offline reporting can display.

## The device profile

```toml
name = "example"
endian = "little"

[image]
# elf_sha256 = "<64-character SHA-256>"
# verify = [{ addr = 0x08000100, n = 16 }]

[stops]
checkpoint = { addr = 0x08000100 }
```

The profile supplies stable names for target locations. `[image]` is optional;
when populated it is checked before phases execute. The commented values show
where an ELF hash and file-backed code range belong, but they are placeholders
and remain disabled here. See
[Device profiles](../index.html#device-profiles) and
[Image checks](../DESIGN.md#image-checks) for the full rules.

## What a run does

```sh
elab check experiments/capture.yaml     # validates files without opening hardware
elab run experiments/capture.yaml
```

1. `elab run` loads the experiment and profile, resolves any typed parameters,
   and starts GDB with the configured ELF.
2. It opens the GDB session, performs the configured image checks (none here),
   and creates the run directory.
3. It executes `baseline`: run to `checkpoint`, then evaluate `$pc`.
4. It prints the capture table, detaches, and writes the manifest.

If `check` fails because `firmware.elf` does not exist, fix the path before
running. `check` does not contact the target.

## Where the evidence lands

```text
runs/capture-<epoch_ms>/
  events.jsonl
  manifest.json
```

The run command prints the exact directory. Evidence goes under `runs/` by
default; `--runs DIR` puts it elsewhere. `events.jsonl` is written while the
experiment runs; its record sequence follows the operations:

```text
phase      capture                  value
baseline   pc                       134217763
```

That table is the terminal summary. In the JSONL, expect the phase, a `stop`
event with the checkpoint and PC, a `capture` event with the reference value,
and a matching `observation` event. Field names are stable; the concrete PC and
timestamps depend on the target.

`manifest.json` records the experiment name, resolved parameters, device name,
specification and profile paths and hashes, `elab_version`, the capture list,
and any supplied ELF hash. This example has no `expect` or `compare` operation,
so there are no expectation failures to report.

There is no `resume` operation. A successful run leaves the core halted at the
capture point; add an explicit `resume` if it should continue.

See [Execution & Evidence](../concepts/execution-and-evidence.md) for the event
and manifest model, and [Recorded results](../index.html#recorded-results) for
the canonical directory description.

## Reading the run back

```sh
elab report runs/capture-<epoch_ms>
elab verify runs/capture-<epoch_ms>
```

`report` renders the saved `pc` observation in a phase table. `verify` checks
that the manifest reports `ok: true` and that its event count matches the JSONL.
It is a consistency check over editable evidence, not proof that the board was
at that address.

## Adapting it

- Replace the checkpoint with a file-backed code address that your firmware
  actually reaches and that is safe to halt at.
- Set a full ELF SHA-256 and verification ranges in `[image]` if run identity
  matters. An empty `[image]` deliberately skips those checks.
- Change `endpoint` or configure `transport.openocd` if elab should manage the
  debug server.
- Add more captures or phases as needed; every stop and resume remains
  explicit, and successful execution leaves the target in its final state.

For the exhaustive operation list, see
[Experiments](../index.html#experiments). For target-state and trust caveats,
see [Target state and limitations](../index.html#target-state-and-limitations).
