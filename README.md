# Tk🥧
Alternatively: **tk-pie**, or **Test Keyboard Please IgnorE**.
A split keyboard design and firmware.


## Directory

### `./lib`
A rust library, and the bulk of the keyboard firmware implementation.
Written using the Embassy framework.

### `./esp32` and `./rp2040`
Rust binaries, one for the rp2040-based tk-pie v1, and another for the
esp32-based v2. Each crate contains two binss, one for each half of the
split keyboard. Most of the actual logic is implemented in `/lib`.

### `./schematic`
KiCad schematics of the keyboard PCBs.

### `./case`
3d-printable files of the keyboard case and related plastics.

### `./editor`
A graphical program for configuring the keyboard layout. Work in progress.


## Compilation target

This Rust workspace contains crates which should be compiled for different targets.
When developing firmware, the target should be set to e.g. `riscv32imac-unknown-none-elf`:

    cargo check --target riscv32imac-unknown-none-elf

And when developing for desktop, the target should be set to your host target.
By default, this is the case. The target can be configured in your editor, or in
`.cargo/config.toml`


## Firmware development (esp32)

Required tools:
- Rust
- `espflash` for flashing the firmware.

To flash:
- plug in the keyboard,
- `cargo r -r -p tk-pie-esp32 --target riscv32imac-unknown-none-elf --bin left` (or `--bin right`)

## Firmware development (rp2040)

Required tools:
- Rust
- `probe-rs` for flashing the firmware. Follow instructions at https://probe.rs/
- [`flip-link`](https://github.com/knurling-rs/flip-link/)
- A debug probe of some kind, I recommend a [Pitaya-Link](https://github.com/makerdiary/pitaya-link)

To flash:
- plug in the probe,
- `cargo r -r -p tk-pie-rp2040 --target thumbv6m-none-eabi --bin left` (or `--bin right`)

### Running tests
The keyboad library comes with some unit tests:
```
cargo test -p tk-pie --target x86_64-unknown-linux-gnu
```
