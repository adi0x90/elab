# CLI reference

`elab` runs phased experiments against an embedded target through GDB/MI, probe-rs, or a serial port, and records the result as JSONL evidence.

```text
elab <COMMAND>
```

| Command | Usage | Purpose |
|---|---|---|
| `run` | `elab run <SPEC> [--runs DIR] [--set NAME=VALUE]...` | Execute phases and save evidence. |
| `report` | `elab report <RUN_DIR> [--format FORMAT]` | Render recorded observations and comparisons; `text` or `markdown`. |
| `verify` | `elab verify <RUN_DIR>` | Re-check a recorded run without hardware. |
| `devices` | `elab devices <DIR>` | List TOML device profiles in a directory. |
| `check` | `elab check <SPEC> [--set NAME=VALUE]...` | Validate a spec and its profile without hardware. |
| `stamp` | `elab stamp <SPEC>` | Write the transport ELF hash into the profile. |
| `ops` | `elab ops` | Print the operation and profile reference. |
| `help` | `elab help [COMMAND]` | Print help. |

Global options are `-h, --help` and `-V, --version`. `--version` prints `elab 0.1.0` for this checkout's workspace.

## Exit and error behavior

| Code | Meaning |
|---|---|
| `0` | Command completed successfully, including `--help` and `--version`. |
| `1` | Validation, setup, execution, expectation, or verification failure. The error is printed to stderr as `elab: <message>`. |
| `2` | Command-line usage error from clap, such as a missing positional argument or an invalid `--format` value. |

`run` can return `1` after it has written evidence: an expectation or comparison failure still produces a failed manifest. `verify` returns `1` when the manifest is not `ok`, an expectation is wrong, a comparison no longer holds, or the recorded event count does not match the file.

## `elab run`

```text
Usage: elab run [OPTIONS] <SPEC>
```

| Argument / option | Required | Default | Meaning |
|---|---|---|---|
| `<SPEC>` | yes | — | Path to the experiment YAML. |
| `--runs <DIR>` | no | `runs` | Base directory for the evidence directory. |
| `--set <NAME=VALUE>` | no | — | Override a declared typed parameter. Repeatable. |

Execution order:

1. Load the YAML, resolve parameters, reject invalid overrides, and expand measurements.
2. Resolve `device` relative to the YAML file's directory and load the TOML profile.
3. If `transport.serial` exists, open it first, then wait 1.5 seconds before attaching the debug transport.
4. Choose the machine: `transport.probe` if present, otherwise `transport.gdb`, otherwise no debug machine.
5. When the GDB backend is selected, optionally start or verify `transport.openocd` first. Image checks then run against `gdb.elf`. For probe-rs, image checks run only when `probe.elf` is set. A serial-only run performs no image checks.
6. Create `runs/<name>-<epoch_ms>/`, record resolved parameters, and execute the phases in one transport session.
7. Detach and close serial, print results, write `manifest.json`, and print the evidence path.

Evidence and output:

- `events.jsonl` contains timestamped phase, operation, capture, observation, comparison, and expectation events.
- A successfully executed run's `manifest.json` records the experiment name, resolved parameters, device name, spec and profile paths and SHA-256 hashes, `elab_version`, captures, published rows, failures, attachments, `ok`, and the event count. A GDB run also records the ELF path and SHA-256; a probe run records them only when an ELF was supplied.
- On a run that completes phase execution, the terminal prints captures, published rows, and attachments, followed by `evidence <path>` after the manifest is written. If the run recorded any `compare` event, it prints the observation comparison table instead of the capture table.
- If execution fails after evidence exists, the manifest is written with `ok: false` and an error message. Saved writes are restored in reverse order and an explicit `halt` is released before the error is returned.
- If `expect` or `compare` fails, the run continues through later phases, records the failure, writes `ok: false`, and exits with `expectations failed`.

```bash
elab run experiments/capture.yaml
elab run experiments/ram-compare.yaml --set address=0x20000000 --set value=1 --runs ./out
```

Setup and image-check errors can occur before the evidence directory exists.

## `elab check`

```text
Usage: elab check [OPTIONS] <SPEC>
```

| Argument / option | Required | Default | Meaning |
|---|---|---|---|
| `<SPEC>` | yes | — | Path to the experiment YAML. |
| `--set <NAME=VALUE>` | no | — | Same typed-parameter overrides as `run`. Repeatable. |

`check` loads the YAML and profile, resolves parameters, expands measurements, rejects duplicate phase names, and checks that a referenced transport ELF exists. The ELF is `gdb.elf` when a GDB transport exists, otherwise `probe.elf` when one is supplied. This GDB-first choice differs from `run`, which selects probe first when both transports are configured.

It does **not** open a transport, resolve stop names or symbol expressions, evaluate expressions, compute the ELF hash, or run `[image]` verification. A successful check prints:

```text
spec ok: 2 phases, device profile 'example' ok, ELF Some("firmware.elf")
```

```bash
elab check experiments/capture.yaml
elab check experiments/ram-compare.yaml --set address=0x20000000
```

## `elab stamp`

```text
Usage: elab stamp <SPEC>
```

Computes the SHA-256 of the experiment's transport ELF, loads the profile named by `device`, sets `[image].elf_sha256`, and writes the profile back as TOML.

- The ELF is `gdb.elf` if a GDB transport is present, otherwise `probe.elf`. With neither, the command fails with `no transport ELF to stamp from`. This GDB-first choice differs from `run`, which selects probe first when both transports are configured.
- The ELF path is read relative to the current working directory.
- The profile is serialized anew. TOML comments and original formatting are not preserved.

On success it prints `stamped <hash> into <profile>`.

```bash
elab stamp experiments/capture.yaml
```

## `elab report`

```text
Usage: elab report [OPTIONS] <RUN_DIR>
```

| Argument / option | Required | Default | Meaning |
|---|---|---|---|
| `<RUN_DIR>` | yes | — | Directory containing `manifest.json` and `events.jsonl`. |
| `--format <FORMAT>` | no | `text` | `text` or `markdown`. |

Prints the recorded run status (`completed` when the manifest says `ok: true`, otherwise `failed`) followed by the observation table. The table aligns observations by phase, retains repeated occurrences as `name#1`, `name#2`, marks absent cells `missing`, and adds numeric deltas relative to the first phase. Long values are shortened only for display; complete values remain in the evidence.

`--format markdown` emits a Markdown table and the comparison lines; it does not change the evidence.

```bash
elab report runs/ram-compare-<timestamp>
elab report runs/ram-compare-<timestamp> --format markdown > comparison.md
```

`report` reads the saved manifest status. It does not recompute comparisons.

## `elab verify`

```text
Usage: elab verify <RUN_DIR>
```

Re-checks a recorded run without hardware:

- recomputes every `compare` from the preceding `observation` events, using the same comparison function as the runner, and requires each recorded comparison flag to be true;
- checks each `expect` event's `got` against `want` with absolute tolerance `1e-6`, and requires its recorded `ok` flag to be true;
- requires the manifest's `ok` field to be `true`;
- requires the manifest's `events` count to equal the number of lines in `events.jsonl`.

On failure it exits `1` and reports the failing check; failed expectations are printed as `FAIL <event>` lines, while manifest and event-count failures report `verification failed`. Runs without observation records can still have numeric expectations checked, but missing observation metadata prevents comparison re-evaluation. This is a consistency check of editable evidence, not attestation: it does not authenticate the record or rehash attachments, firmware, or configuration.

```bash
elab verify runs/ram-compare-<timestamp>
```

## `elab devices`

```text
Usage: elab devices <DIR>
```

Reads every file in `<DIR>` with a `.toml` extension, sorts the paths, loads each as a device profile, and prints the profile name and path. Any invalid profile fails the command.

```text
esp32c6-jtag-l04     devices/esp32c6-jtag-l04.toml
example              devices/example.toml
serial               devices/serial.toml
```

```bash
elab devices devices
```

## `elab ops`

```text
Usage: elab ops
```

Prints the built-in operation and profile reference. It opens no files and no hardware. The same content is summarized in [Operations](operations.md) and [Experiment schema](experiment-schema.md).

## Paths and environment

| Item | Resolution |
|---|---|
| Experiment `device` path | Relative to the directory containing the YAML spec. |
| Transport ELF path | Relative to the current working directory, as stated by the CLI help. |
| `--runs` directory | Relative to the current working directory. |
| Evidence directory | `<runs>/<experiment name>-<epoch milliseconds>/`. |
| Attachment files | `<run>/attachments/<name>.bin`, with `-2`, `-3`, ... when a name repeats. |

`ELAB_GDB` overrides the GDB executable used by the GDB backend; the default is `gdb-multiarch`. Probe support exists only in builds made with `--features probe`; a probe transport in a build without that feature fails with a message to rebuild. Serial support is always compiled.

See [Operations](operations.md) for operation fields and transport capability details, and [Experiment schema](experiment-schema.md) for the YAML and TOML shapes. For installation and the narrative overview, see the [README](../index.html); for design background, see [Architecture](../DESIGN.md).
