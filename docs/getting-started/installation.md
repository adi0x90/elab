# Installation

`elab` is a Rust command-line tool. Installing it builds one `elab` binary;
everything that touches a board — GDB, OpenOCD, the probe, and the serial
device — is external.

## What you need

| Requirement | Needed for |
|---|---|
| Rust and Cargo | Building or installing `elab`. |
| A GDB executable that supports your target | GDB experiments. |
| A debug server, such as OpenOCD | GDB experiments. |
| A supported probe and probe-rs | Optional probe experiments. |
| Permission to open the target's serial device | Serial experiments and UART operations. |
| The target's ELF file | Symbol expressions and optional image checks. |

The GDB backend starts one GDB/MI session, uses hardware breakpoints, and sends
OpenOCD-style `monitor halt` and `monitor reset` commands. A different debug
server may need adaptation.

## Install from crates.io

```sh
cargo install elab
```

Cargo puts the binary in its binary directory. That directory must be on your
`PATH`; check with:

```sh
elab --help
```

## Install from a checkout

```sh
git clone https://github.com/adi0x90/elab.git
cd elab
cargo build --locked --release -p elab
cargo install --locked --path crates/elab-cli
```

The build alone leaves the binary at `target/release/elab`. The `cargo install`
step is what places `elab` on your `PATH`.

## Choose the GDB executable

The default GDB executable is `gdb-multiarch`. To use another one, set
`ELAB_GDB` to its path before running an experiment:

```sh
export ELAB_GDB=/path/to/gdb-multiarch
```

`ELAB_GDB` names the executable only; arguments belong in your wrapper or GDB
configuration, not in the variable.

## Build probe-rs support

The default installation does not include the probe-rs backend. Build it from a
checkout with the `probe` feature:

```sh
cargo build --locked --release -p elab --features probe
```

To install that probe-enabled binary:

```sh
cargo install --locked --path crates/elab-cli --features probe
```

Probe support is experimental and limited; see
[Hardware Setup](../guides/hardware-setup.md#probe-rs-transport) before relying
on it.

## Next

- [First Experiment](first-experiment.md) walks through the checked-in capture
  template.
- [Hardware Setup](../guides/hardware-setup.md) explains device profiles,
  transports, and OpenOCD lifecycle management.
- [Troubleshooting](../guides/troubleshooting.md) covers startup and connection
  failures.
