# RAM Compare

`experiments/ram-compare.yaml` demonstrates a baseline, a same-value store, a
mutation, and a recovery, all in one debug session. It is a memory-access and
restoration example: it does not test how running firmware reacts to the byte.
The target stays halted from `baseline` until the final `resume`.

## Set a writable address

The template uses placeholders, not target-validated values:

- `experiments/ram-compare.yaml` names `firmware.elf`, which is not shipped.
- The sample command uses `address=0x20000000`, an illustrative SRAM address.
  Choose a location that is actually writable on your target.
- `devices/example.toml` points `checkpoint` at `0x08000100`, which this
  experiment does not use, and leaves `[image]` empty, so no identity check is
  performed.

Writing the wrong address can fault, corrupt firmware state, or silently do
nothing useful. A byte restore cannot undo peripheral effects, so confirm that
the selected location is safe to modify before running.

```sh
elab check experiments/ram-compare.yaml --set address=0x20000000 --set value=1
elab run   experiments/ram-compare.yaml --set address=0x20000000 --set value=1
```

`check` resolves parameters, expands measurements, and validates the profile and
ELF path without opening hardware. `run` accepts the same overrides.

## Parameters and measurements

```yaml
parameters:
  address: { kind: address }
  value:   { kind: u8, default: 0 }

measurements:
  byte:
    - { op: capture, name: current_byte, expr: "*(unsigned char*)${address}" }
    - { op: attachment, name: bytes, at: "${address}", len: 1 }
```

- `address` has no default and is therefore required. `value` defaults to `0`
  but the example invocation overrides it.
- Typed inputs accept decimal or `0x` hex where appropriate and are checked
  before any transport opens. Unknown, repeated, missing, or out-of-range
  overrides fail early; resolved values are saved in the run event stream and
  manifest.
- Parameter replacement is static. `${address}` becomes a literal address in
  every matching string during preparation; `${current_byte}` is filled at
  runtime from the capture. Keep parameter and capture names distinct.
- `measurement byte` expands in place, in order: read the byte into
  `current_byte`, then save a one-byte attachment named `bytes`. Both become
  observations.

The parameter types and override rules are listed under
[Reusing an experiment](../index.html#reusing-an-experiment).

## Phase by phase

### Baseline

```yaml
- name: baseline
  ops:
    - { op: halt }
    - { op: measure, name: byte }
```

`halt` stops the core without resetting it. The measurement then reads the
original byte and stores the one-byte snapshot. There is no automatic resume;
the target remains halted for the next phase.

### Same-value store

```yaml
- { op: write, id: sham, at: "${address}", kind: u8, value: "${current_byte}" }
- { op: measure, name: byte }
- { op: restore, write: sham }
- { op: compare, left: same_value.bytes, right: baseline.bytes }
```

This writes back the captured baseline value under the write id `sham`, reads the
byte again, restores the exact saved bytes, and compares the two snapshots.
It shows that the write path and explicit restore complete without changing the
observed byte.

### Mutation

```yaml
- { op: write, id: edit, at: "${address}", kind: u8, value: "${value}" }
- { op: measure, name: byte }
- { op: compare, left: mutation.bytes, right: mutation.edit.after }
- { op: compare, left: mutation.bytes, right: baseline.bytes, relation: not_equal }
```

The named write saves the original byte before mutation, writes the parameter
value, and verifies the readback. The first comparison checks the attachment
against the write's recorded `after` bytes. The second checks that the mutation
actually differs from the baseline. Choose `value` different from the byte
already at `address`; otherwise `not_equal` correctly fails.

### Recovery

```yaml
- { op: restore, write: edit }
- { op: measure, name: byte }
- { op: compare, left: recovery.bytes, right: baseline.bytes }
- { op: resume }
```

`restore` writes back the bytes saved by `edit`, reads them back, and removes the
active id. The comparison checks byte equality with the baseline. `resume` is
explicit; without it, a successful run would leave the core halted. Failed
comparisons do not abort, so this recovery phase runs even when an earlier
assertion failed.

## What the comparisons mean

| Reference | Relation | Expected |
|---|---|---|
| `same_value.bytes` vs `baseline.bytes` | equal | same byte after the same-value write and restore |
| `mutation.bytes` vs `mutation.edit.after` | equal | the snapshot matches the verified write |
| `mutation.bytes` vs `baseline.bytes` | not_equal | the mutation differs from the baseline |
| `recovery.bytes` vs `baseline.bytes` | equal | the saved byte was restored |

`compare` reads recorded observations; it never re-evaluates the target.
Attachments are byte observations, so they support exact equality and inequality
only. If a mutation value equals the baseline byte, the `not_equal` comparison
fails while the recovery phase still runs.

## Evidence, report, and verify

```text
runs/ram-compare-<epoch_ms>/
  events.jsonl
  manifest.json
  attachments/
    bytes.bin       # baseline
    bytes-2.bin     # same_value
    bytes-3.bin     # mutation
    bytes-4.bin     # recovery
```

Repeated attachment names keep every file; the manifest records each chosen name
and the events record each path. Writes add `before` and `after` bytes for
`same_value.sham` and `mutation.edit`, plus named-write observations such as
`mutation.edit.after`.

Because the experiment contains comparisons, `elab run` prints the observation
table automatically. The table uses one column per phase and numeric deltas
relative to the first phase; byte cells are shown as `hex:`-prefixed values.

```sh
elab report runs/ram-compare-<epoch_ms>
elab report runs/ram-compare-<epoch_ms> --format markdown > comparison.md
elab verify runs/ram-compare-<epoch_ms>
```

`report` renders the saved rows and each comparison's pass/fail mark. `verify`
recomputes comparisons from preceding observations in event order and also
checks the manifest status and event count. It does not rehash the attachments,
ELF, or sources, so it confirms that the record is internally consistent, not
that the hardware behaved as recorded. See
[Comparing observations and exporting results](../index.html#comparing-observations-and-exporting-results)
and [Report and verify](../concepts/execution-and-evidence.md#report-and-verify).

## Restoration semantics and safe adaptation

- A write saves the old bytes before attempting the mutation and verifies the
  new readback. A restore writes the exact saved bytes and verifies them again.
- An id remains active until restored. Active overlapping writes must be
  restored in reverse order.
- On an execution error, the runner restores remaining saved writes in reverse
  order on a best-effort basis. Writes already restored explicitly are removed
  from rollback. If the run had explicitly halted the core, it then attempts to
  resume; a failure is reported with the original error.
- Restoration is not a transaction or an undo for a reset, power cycle,
  peripheral state, or firmware action. It can fail if the debug connection is
  lost.

Before running on real hardware, set a known writable SRAM location, a mutation
value different from the baseline byte, a real ELF path, and image checks if run
identity matters. Keep the target halted through the phases unless you have
separately verified behavior when firmware runs between observations.

See [Reusing an experiment](../index.html#reusing-an-experiment) for the
canonical write and restore rules, and
[Target state and limitations](../index.html#target-state-and-limitations) for
the broader caveats.
