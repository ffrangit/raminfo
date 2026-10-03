# raminfo

`raminfo` is a command-line tool for inspecting RAM on Linux. It reads memory module details from the SMBIOS table exposed by the kernel and current memory usage from `/proc/meminfo`. It does not require `dmidecode` or run other programs to collect this information.

## What it shows

- Total memory visible to Linux, displayed in suitable binary units.
- For each device in an SMBIOS system-memory array: slot or board position, bank, type, form factor, manufacturer, model, serial number, capacity, ranks, data and total widths, speeds, and voltages reported by the firmware.
- Empty slots with `--all` and current RAM and swap usage with `--usage`.

Module details depend on what the firmware reports. When a value is missing, `raminfo` indicates that it is unavailable. Memory visible to Linux can be lower than installed capacity. A difference between total width and data width alone does not prove that ECC is enabled.
The text output escapes control characters in firmware-provided strings. The JSON output preserves those characters using JSON escapes.

## Requirements

- Linux with `/sys/firmware/dmi/tables/DMI` available.
- Rust with support for the 2024 edition and Cargo to build the program.
- Permission to read the SMBIOS table. Many systems require `sudo`; `--usage` and `--help` do not read that table.

## Clone and build

```sh
git clone https://github.com/ffrangit/raminfo.git
cd raminfo
cargo build --release
```

The build creates `target/release/raminfo`.

## Option 1: run from the repository

```sh
sudo ./target/release/raminfo
sudo ./target/release/raminfo --json
```

`sudo` grants access to the SMBIOS table when Linux restricts it. `./target/release/raminfo` is the path to the compiled program inside the repository. Run these commands from the `raminfo` directory.

## Option 2: install the `raminfo` command

After building, copy the executable to `/usr/local/bin`:

```sh
sudo install -m 755 target/release/raminfo /usr/local/bin/raminfo
```

`install` copies the file and makes it executable (`755`). You can then run it from any directory:

```sh
sudo raminfo
sudo raminfo --json
```

After changing the code, run `cargo build --release` and the `sudo install ...` command again to update the installed copy. If `sudo` cannot find `raminfo` by name, use `sudo /usr/local/bin/raminfo`.

## Options

| Option | Description |
| --- | --- |
| `--json` | Outputs JSON for scripts. Capacities and usage are in bytes, speeds in MT/s, widths in bits, and voltages in mV. Missing values are `null`. |
| `--slot NAME` | Shows slots matching their SMBIOS name, ignoring ASCII letter case. Quote names containing spaces: `--slot "Slot A"`. If the firmware repeats a name, all matching slots are shown. |
| `--all` | Includes empty slots. Can be combined with `--slot` and `--json`. |
| `--usage` | Shows total, available, and estimated used RAM, plus total, free, and used swap. It reads only `/proc/meminfo`, so it does not require `sudo`. It can be combined with `--json`, but not with `--slot` or `--all`. |
| `--help` | Shows help without requiring `sudo`. |

Examples using the installed command:

```sh
sudo raminfo --slot "Slot A"
sudo raminfo --all
raminfo --usage
raminfo --usage --json
raminfo --help
```

Used RAM is estimated as `MemTotal - MemAvailable`; `MemAvailable` is a kernel estimate. The program does not elevate privileges on its own: if access is denied, it asks you to run it again with `sudo`.

## Verification

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```
