# Execution & Evidence

A run is one experiment file, one device profile, and one transport session. The
CLI resolves inputs and expands reusable operations before opening hardware, then
executes the phases in order and records what happened as JSONL plus a manifest.

This page describes the model. The [experiment reference](../index.html#experiments)
and [architecture](../DESIGN.md#execution) remain canonical for individual
operation fields and transport behavior.

## Phases and ordered operations

```yaml
phases:
  - name: baseline
    ops:
      - { op: stop, at: checkpoint }
      - { op: capture, name: pc, expr: "$pc" }
```

- Phase names are labels; `baseline`, `change`, and `recovery` are conventions,
  not special behavior. Duplicate phase names are rejected before execution.
- Operations run top to bottom. `{ op: measure, name: ... }` expands in place
  into the ordered operations declared under `measurements:`; nesting is allowed,
  recursion is rejected.
- A positive `repeat` runs a phase several times in the same session. Repeated
  phases are labelled `name[1]`, `name[2]`, and so on.
- Assertion failures are recorded and later operations continue. The manifest
  is written with `ok: false` and the CLI exits with an error after evidence is
  saved. Execution errors stop the run and trigger the best-effort write
  rollback described below.

See [First Experiment](../getting-started/first-experiment.md) for a complete
first run and [Experiments](../index.html#experiments) for file-level fields.

## One debug session

`elab run` opens the configured serial link first, then the GDB or probe-rs
machine, checks the configured image identity, creates the run directory, and
executes every phase without reattaching. Captures, writes, stops, and
observations therefore belong to the same attachment.

A shared session does not make observations simultaneous. Each value keeps its
own position and timing in the event stream; use `repeat`, `halt`, `resume`, and
`sleep` to control when it was read.

The run directory is created after transport setup. A setup failure can stop the
run before any evidence exists.

## Captures and `${name}` substitution

```yaml
- { op: capture, name: pc, expr: "$pc" }
- { op: capture, name: sp, expr: "$sp" }
- { op: capture, name: next, expr: "${sp} + 4" }
```

`capture` evaluates one expression against the target, saves that value, prints
it in the terminal table, and emits both a `capture` event and an `observation`.
Later operations substitute `${name}` in expressions, addresses, and write values
with the saved value.

- `$pc`, `$sp`, and other GDB registers keep their normal meaning. Only the
  `${...}` form is substituted.
- A name can be reused; every reading stays in the output and in event order.
  Substitution uses the most recent value assigned to that name.
- An unbound `${name}` is left as written, so a typo is not silently replaced.
- Parameter substitution happens statically while the experiment is prepared.
  Parameter names and runtime capture names are separate namespaces; keep them
  distinct to avoid confusing one for the other.

Exhaustive substitution and capture rules are in the
[experiment guide](../index.html#experiments).

## Explicit halt, resume, and stops

`halt` stops the core immediately without resetting or inserting a breakpoint.
`resume` continues and returns once the transport acknowledges running; it does
not wait for a stop. `sleep` waits on the host and does not change target state.
Consequently, `sleep` alone does not give a halted target time to run.

`stop` runs to a named hardware breakpoint from the device profile and records
the program counter. `watch` waits for one hardware write-watchpoint change,
records the stop, and removes the watch.

Execution is explicit: a successful run leaves the target in the state produced
by its final operation. Add a final `resume` if the target should be left
running. If an execution error occurs after an explicit `halt`, the runner
attempts to resume only after restoring saved writes; a failed resume is reported
with the original error.

## Writes, restores, and rollback

```yaml
- { op: write, id: edit, at: "${address}", kind: u8, value: "${value}" }
- { op: restore, write: edit }
```

A memory write:

1. Reads and saves the original bytes before attempting the mutation.
2. Writes the typed, encoded value and reads it back.
3. Emits a `write` event. A named write also records
   `phase.id.before` and `phase.id.after` observations, which `compare` can use.

An `id` stays active until an explicit `restore` reads back the exact saved bytes,
emits a `restore` event, and removes the write from rollback. After that the id
can be reused. Overlapping active writes must be restored in reverse order; a
restore that overlaps a later write is rejected.

On an execution error, the runner walks the remaining saves in reverse order and
attempts to write back the original bytes. It reports failed restores and
readback mismatches. This is best-effort rollback, not a transaction: it cannot
undo peripheral side effects, resets, power cycles, firmware actions, or external
effects. Losing the debug connection can also prevent restoration.

An assertion failure does not trigger rollback. That is why comparison failures
continue into an explicit recovery phase.

## Observations and comparisons

Captures, attachments, published fields (`x`, `count`, channels), and named
writes become typed observations: either a scalar or hex-encoded bytes.

`compare` reads those recorded observations; it never evaluates a new target
expression.

```yaml
- { op: compare, left: mutation.bytes, right: baseline.bytes, relation: not_equal }
- { op: compare, left: recovery.output, right: baseline.output, tolerance: 0.0001 }
```

- References use `phase.name`. Add `#1`, `#2`, and so on when a name occurs
  more than once in a phase. Repeated phases use their iteration label, such as
  `snapshot[2].value`.
- An unqualified reference to several occurrences fails as ambiguous instead of
  selecting the latest value.
- Relations are `equal` (default), `not_equal`, and `greater`. Numeric tolerance
  is absolute and defaults to zero. Bytes and text support exact equality and
  inequality only.
- Missing observations, incompatible types, invalid tolerances, and nonfinite
  numbers fail the comparison.
- A failed comparison records a failure and continues, so later recovery
  operations still run.

The example pages show this in practice:
[Capture](../examples/capture.md) and [RAM Compare](../examples/ram-compare.md).

## Evidence layout

A successful run directory has this shape:

```text
runs/<name>-<epoch_ms>/
  events.jsonl
  manifest.json
  attachments/          # only when an attachment op ran
```

`events.jsonl` is written as the run proceeds, one JSON object per line, with a
`ts_ms` timestamp on each event. Attachment files are written under
`attachments/`; a repeated attachment name keeps every file by adding `-2`,
`-3`, and so on.

Event field names are stable for the common operations:

```json
{"event":"phase","name":"baseline","ts_ms":1700000000000}
{"event":"stop","phase":"baseline","at":"checkpoint","pc":"0x8000123","ts_ms":1700000000001}
{"event":"capture","phase":"baseline","name":"pc","expr":"$pc","value":"134217763","ts_ms":1700000000002}
{"event":"observation","phase":"baseline","name":"pc","occurrence":1,"value":{"type":"scalar","value":{"UInt":134217763}},"ts_ms":1700000000003}
```

Values above are illustrative placeholders, not a recorded run. Scalar
observations wrap the typed value; integer captures serialize as `UInt`.

`manifest.json` is written at the end. A successful manifest records the
experiment name, resolved parameters, device name, specification and profile
paths and SHA-256 hashes, `elab_version`, captures, published rows, failures,
attachments, and any supplied ELF path and hash. An execution error after
evidence creation still writes a manifest with `ok: false`, the error, and the
event count. Setup errors can occur before a run directory exists.

## Report and verify

```sh
elab report runs/ram-compare-<timestamp>
elab report runs/ram-compare-<timestamp> --format markdown > comparison.md
elab verify runs/ram-compare-<timestamp>
```

- `report` renders the saved observations without hardware. It aligns values by
  phase, preserves repeated values, and shows numeric deltas relative to the
  first phase. Absent cells are marked `missing`; only display is shortened,
  never the stored value. Runs containing comparisons also print this table at
  the end of `elab run`.
- `verify` recomputes comparison outcomes from preceding observations in event
  order. It also checks numeric `expect` values with the runner's `1e-6`
  absolute tolerance, their recorded flags, the manifest event count, and
  `manifest.ok`. It fails if a recorded comparison does not recompute true.
- Older runs without observation records can still be verified, but their
  comparison report cannot reconstruct the missing observation metadata.

## Limitations

- **No transactions.** A run is a sequence of operations with best-effort
  rollback for saved memory writes. It is not an atomic commit or undo system.
- **Restoration is narrow.** Writing back saved bytes cannot reverse register
  side effects, peripheral state, resets, power cycles, firmware actions, or
  anything outside the addressed memory. Restoration can also fail.
- **Evidence is editable.** Events and manifests are plain, unsigned files.
  Hashes are recorded for inspection; `elab verify` does not rehash attachments,
  firmware, or source configuration, and does not attest that hardware behaved
  as recorded. Treat verification as consistency checking of the record.
- **The target is trusted input.** GDB expressions can modify the target, and a
  profile's `[power] cycle` runs a local command. Profiles and specifications
  are not sandboxed; run only files you trust.
- **Waits are not global deadlines.** GDB waits are bounded by inactivity, not a
  total experiment deadline. Check target and debugger state after an
  interrupted run.

See [Recorded results](../index.html#recorded-results) and
[Target state and limitations](../index.html#target-state-and-limitations) for
the canonical details.
