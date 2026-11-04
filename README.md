# astro-hd

[![crates.io](https://img.shields.io/crates/v/astro-hd.svg)](https://crates.io/crates/astro-hd)
[![downloads](https://img.shields.io/crates/d/astro-hd.svg)](https://crates.io/crates/astro-hd)
[![docs.rs](https://img.shields.io/docsrs/astro-hd)](https://docs.rs/astro-hd)
[![CI](https://github.com/nimblemo/astro-hd/actions/workflows/ci.yml/badge.svg)](https://github.com/nimblemo/astro-hd/actions/workflows/ci.yml)
[![release](https://img.shields.io/github/v/release/nimblemo/astro-hd)](https://github.com/nimblemo/astro-hd/releases/latest)
[![license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**astro-hd** is a fast command-line tool that calculates a **Human Design** chart from a birth date, time and UTC offset. Planetary positions come from the `astro-rust` library; the report is rendered as a colorized terminal table, JSON or YAML.

## Installation

```bash
cargo install astro-hd
```

The binary is installed as `astro-hd` (usually into `~/.cargo/bin`).

## Quick Start

```bash
astro-hd --date 1986-05-19 --time 12:00 --utc +6
```

`--date` is `YYYY-MM-DD`, `--time` is `HH:MM`, `--utc` is the UTC offset of the birthplace (e.g. `+3`, `-5`, `+5.5`).

## Usage

### Options

| Flag | Short | Description |
| :--- | :--- | :--- |
| `--date` | `-d` | Birth date in `YYYY-MM-DD` format. |
| `--time` | `-t` | Birth time in `HH:MM` format. |
| `--utc` | `-u` | Timezone offset (e.g., `+3`, `-5`, `+5.5`). |
| `--scenarios` | | Comma-separated display scenarios (see below). |
| `--preset` | | Named scenario set: `full`, `short`, `summary`, `business`, `relationships`, `variables`, `genekeys`, `venus`, or a user-defined preset. Conflicts with `--scenarios`. |
| `--detail` | | Detail level: `detailed` (default) or `compact`. |
| `--short` | | Alias for `--preset short`. |
| `--format` | `-f` | Output format: `table` (default), `json`, `yaml`. |
| `--lang` | `-l` | Language: `ru` (default), `en`, `es`. |
| `--save` | | Save output to a file. Without a value, the name is generated as `hd_chart_<date>_<time>.txt`. |
| `--no-pager` | | Disable interactive paging of long table output. |

Long table output is shown page by page when the terminal is interactive:
**Space** — next page, **Enter** — next line, **q** — quit. Paging is skipped
automatically when output is redirected or piped, and can be disabled with
`--no-pager`.

### Display Scenarios

The report is assembled from independent blocks (scenarios), always rendered in this canonical order:

| Scenario | Content |
| :--- | :--- |
| `core` | Date, Type, Profile, Authority, Strategy, Incarnation Cross |
| `incarnation` | Incarnation Cross with its description, the four cross gates, their gate descriptions and Gene Keys |
| `business` | Business keys for active gates |
| `channels` | Active channels |
| `planets` | Combined Design/Personality planet table |
| `gates` | Gate and line descriptions for every planet (text only) |
| `genekeys` | Gene Keys of active gates: shadow, gift and siddhi, ordered by planet significance |
| `venus` | Venus Sequence: six spheres and steps 11–23 |
| `centers` | Centers with normal/distorted behavior |
| `fear` | Fears by gate |
| `sexuality` | Sexuality by gate |
| `love` | Love by gate |
| `variables` | Motivation, Vision, Environment, Diet |
| `circuits` | Circuit scores |

`--detail compact` drops descriptions where they are optional (core, incarnation, channels, planets, genekeys, centers, circuits) and skips `gates`.

Built-in presets:

| Preset | Scenarios | Detail |
| :--- | :--- | :--- |
| `full` | all scenarios | detailed |
| `short` | core, channels, planets, centers, fear, sexuality, love | compact |
| `summary` | core | compact |
| `business` | core, business, channels, planets, circuits | detailed |
| `relationships` | core, centers, fear, sexuality, love | detailed |
| `variables` | core, variables | detailed |
| `genekeys` | core, planets, genekeys | detailed |
| `venus` | core, venus | detailed |

JSON and YAML output always contain the full chart; scenarios affect only the table.

### Configuration

Defaults are stored in `config.json`:

| OS | Path |
| :--- | :--- |
| Windows | `%APPDATA%\nimblemo\astro-hd\config\config.json` |
| Linux | `~/.config/astro-hd/config.json` |
| macOS | `~/Library/Application Support/com.nimblemo.astro-hd/config.json` |

```json
{
  "language": "ru",
  "output": {
    "detail": "detailed",
    "scenarios": ["core", "channels", "planets", "centers"]
  },
  "presets": {
    "my_reading": {
      "detail": "compact",
      "scenarios": ["core", "centers"]
    }
  }
}
```

An empty `scenarios` list means all scenarios. User-defined presets take precedence over built-in ones.

```bash
astro-hd presets list                        # list presets with descriptions
astro-hd config                              # show current defaults
astro-hd config --list-scenarios             # list scenarios and presets
astro-hd config --set-lang en                # change default language
astro-hd config --set-scenarios core,centers # set default scenarios
astro-hd config --set-detail compact         # set default detail level
astro-hd config --set-preset short           # apply a preset as default
```

Priority: CLI flags (`--scenarios` / `--preset` / `--detail`) > config file > built-in defaults.

### Examples

**Concise table output:**

```bash
astro-hd -d 1986-05-19 -t 12:00 -u +5 --short
```

**Export to JSON:**

```bash
astro-hd -d 1990-05-15 -t 14:30 -u +3 --format json > chart.json
```

**Save to a file:**

```bash
astro-hd -d 1990-05-15 -t 14:30 -u +3 --save my_chart.txt
```

**English output:**

```bash
astro-hd -d 1990-05-15 -t 14:30 -u +3 --lang en
```

**Selected scenarios:**

```bash
astro-hd -d 1990-05-15 -t 14:30 -u +3 --scenarios core,channels,centers --detail compact
```

**Preset:**

```bash
astro-hd -d 1990-05-15 -t 14:30 -u +3 --preset business
```

**Venus Sequence:**

```bash
astro-hd -d 1990-05-15 -t 14:30 -u +3 --preset venus
```

## Prebuilt binaries

No Rust toolchain required — every release ships ready-to-run binaries for:

| Platform | Target triple |
| :--- | :--- |
| Linux x86_64 (glibc) | `x86_64-unknown-linux-gnu` |
| Linux x86_64 (static, musl) | `x86_64-unknown-linux-musl` |
| macOS Intel | `x86_64-apple-darwin` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |

Files are named `astro-hd-v<VERSION>-<TARGET>` (`astro-hd-v<VERSION>-<TARGET>.exe` on Windows), and each binary has a `.sha256` checksum next to it. Browse them on the [releases page](https://github.com/nimblemo/astro-hd/releases/latest).

### Linux / macOS

```bash
VERSION=0.3.0
TARGET=x86_64-unknown-linux-musl   # see the table above for other platforms
BIN="astro-hd-v${VERSION}-${TARGET}"
BASE="https://github.com/nimblemo/astro-hd/releases/download/v${VERSION}"

curl -fLO "${BASE}/${BIN}"
curl -fLO "${BASE}/${BIN}.sha256"
sha256sum -c "${BIN}.sha256"        # macOS: shasum -a 256 -c "${BIN}.sha256"

chmod +x "${BIN}"
sudo install -m 755 "${BIN}" /usr/local/bin/astro-hd
```

### Windows (PowerShell)

```powershell
$Version = "0.3.0"
$Bin = "astro-hd-v$Version-x86_64-pc-windows-msvc.exe"
$Base = "https://github.com/nimblemo/astro-hd/releases/download/v$Version"

Invoke-WebRequest "$Base/$Bin" -OutFile $Bin
Invoke-WebRequest "$Base/$Bin.sha256" -OutFile "$Bin.sha256"

$expected = (Get-Content "$Bin.sha256").Split(' ')[0].Trim().ToUpper()
$actual = (Get-FileHash $Bin -Algorithm SHA256).Hash
if ($actual -ne $expected) { throw "Checksum mismatch" }

New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\astro-hd" | Out-Null
Move-Item $Bin "$env:LOCALAPPDATA\astro-hd\astro-hd.exe" -Force
$env:Path += ";$env:LOCALAPPDATA\astro-hd"   # add permanently via System Properties → Environment Variables
```

## From the Git repository

```bash
cargo install --git https://github.com/nimblemo/astro-hd --tag v0.3.0
```

## From source

```bash
git clone https://github.com/nimblemo/astro-hd.git
cd astro-hd
cargo build --release
# binary: ./target/release/astro-hd
```

## Requirements

- **Rust** — only for `cargo install` / building from source.
- **Nerd Font** (optional) — the table uses Nerd Font symbols for zodiac signs and planets. Install e.g. _JetBrainsMono Nerd Font_ and select it in your terminal for the best look.
- Gate and center descriptions are embedded in the binary: no data files or network access are needed at runtime.

## Project Structure

- `src/main.rs`: entry point and command dispatch.
- `src/cli.rs`: CLI argument parsing and terminal output formatting.
- `src/calc.rs`: core Human Design logic and chart assembly.
- `src/astro_calc.rs`: astronomical calculations wrapper.
- `src/scenario.rs`: display scenarios, detail levels and presets.
- `src/venus.rs`: Venus Sequence map (steps 11–23) assembled from existing positions.
- `src/config.rs`: user configuration and config path resolution.
- `src/data/`: data models and the embedded gates database.
- `data/`: gate database and Venus Sequence JSON files bundled into the binary at build time.
- `locales/`: translations (`en`, `ru`, `es`).

## Development

```bash
cargo build            # debug build
cargo test --all-targets
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
```

`build.rs` downloads the gate database into `data/` if the files are missing (they are committed to the repository, so a normal build needs no network access).

### Benchmarks and load testing

```bash
cargo bench                                  # criterion micro-benchmarks
cargo run --example load_test --release      # throughput, 10 000+ charts
```

Typical performance results:

- **Calculation speed**: ~80–120 µs per chart.
- **Throughput**: ~8 000+ charts/sec (multi-threaded).

## Releasing

Releases are automated by GitHub Actions:

1. **`astro-rust`** (astronomy library) must be published first: push a `v2.1.0` tag to [nimblemo/astro-rust](https://github.com/nimblemo/astro-rust) — the `Publish` workflow pushes the crate to crates.io.
2. In this repository, bump `version` in `Cargo.toml`, refresh `Cargo.lock` (`cargo update -p astro-rust`), commit, and push a matching tag:

   ```bash
   git tag v0.3.0
   git push origin v0.3.0
   ```

3. The `Release` workflow then:
   - verifies the tag matches `Cargo.toml`, runs the test suite;
   - builds ready-to-run binaries for Linux (glibc, musl), macOS (Intel, Apple Silicon) and Windows;
   - publishes the binaries with `.sha256` checksums and generated release notes to GitHub Releases;
   - publishes the crate to crates.io.

The crates.io step requires a `CARGO_REGISTRY_TOKEN` repository secret (an API token from <https://crates.io/settings/tokens>). If the version is already published, the step is skipped.

## License

MIT — see [LICENSE](LICENSE).
