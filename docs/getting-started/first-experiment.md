# First Experiment

`experiments/capture.yaml` is the smallest useful debug experiment: run to a
named stop, read the program counter, and keep the result. The checked-in
experiment and profile are templates. They establish no board compatibility and
are not safe to run until their placeholders match your target.

For a line-by-line explanation of this same experiment, see
[Capture](../examples/capture.md).

## 1. Adapt the profile and experiment

The experiment references `devices/example.toml`:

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

The profile supplies the named stop:

```toml
[stops]
checkpoint = { addr = 0x08000100 }
```

Replace at least:

- `checkpoint`: `0x08000100` is a placeholder. Use a file-backed code address
  your firmware reaches and that is safe to halt at.
- `elf`: `firmware.elf` is not shipped. Build or supply an ELF for the target.
- `endpoint`: nothing is listening at `127.0.0.1:3333` until you start a debug
  server there, or configure `transport.openocd` so `elab` manages one.

Two path rules matter:

- The `device` path is relative to the YAML file, so `../devices/example.toml`
  means `devices/example.toml` when invoked from the repository root.
- The `elf` path is relative to the directory where you invoke `elab`, not to
  the YAML file.

The empty `[image]` section performs no ELF or live-memory identity check. Add
the checks described in [Hardware Setup](../guides/hardware-setup.md#image-checks)
before trusting a run against a target whose firmware identity matters.

## 2. List the profiles

```sh
elab devices devices
```

This prints each profile's `name` and path. It parses the TOML, so a broken
profile fails here before any hardware is touched.

## 3. Check the files without hardware

```sh
elab check experiments/capture.yaml
```

`check` loads the experiment and profile, resolves typed parameters, and verifies
that the transport ELF path exists. It does not connect to the target. If it
reports `ELF path '...' does not exist`, fix the path relative to your current
directory.

## 4. Run it

Make sure a compatible debug server is listening on the endpoint, then:

```sh
elab run experiments/capture.yaml
```

The run opens one GDB session, performs any configured image checks, then
executes `baseline`: run to `checkpoint`, evaluate `$pc`, and save it as `pc`.
On success it prints a table like:

```text
phase      capture                  value
baseline   pc                       <value>
evidence runs/capture-<epoch_ms>
```

The exact value depends on your firmware. Evidence defaults to `runs/`; pass
`--runs DIR` to put it elsewhere.

Each run directory contains:

```text
runs/capture-<epoch_ms>/
  events.jsonl
  manifest.json
  attachments/     # only when an attachment operation ran
```

`events.jsonl` is written as the run proceeds. `manifest.json` is written at the
end and records the spec, profile, hashes, captures, and run status. See
[Execution & Evidence](../concepts/execution-and-evidence.md) for the field
model.

The experiment has no `resume` operation. A successful run leaves the target in
the state produced by the final operation, so this template leaves the core
halted after the capture. Add an explicit `resume` if the target should be left
running.

## 5. Verify the recording

Use the directory printed by `elab run`:

```sh
elab verify runs/capture-<epoch_ms>
```

It prints a summary such as:

```text
manifest ok=true expects=0 comparisons=0 failed=0
```

Verification recomputes recorded expectations and comparisons, checks the event
count, and requires the manifest to report success. It is a consistency check of
editable evidence; it does not attest that the board behaved as recorded.

## Next

- [Hardware Setup](../guides/hardware-setup.md) covers device profiles, image
  checks, serial, OpenOCD, and probe-rs.
- [Troubleshooting](../guides/troubleshooting.md) covers GDB, OpenOCD, serial,
  and identity-check failures.
- [Capture](../examples/capture.md) explains this experiment's operations and
  evidence in more detail.
