# Human Design CLI (hd-cli)

A high-performance Rust-based command-line interface for calculating and displaying **Human Design** charts. It uses the `astro-rust` library for precise astronomical calculations and provides a beautiful, colorized terminal output.

## Features

- **Precise Calculations**: Accurate positions for Sun, Earth, Moon, Lunar Nodes, and all planets.
- **Full Chart Analysis**: Calculates Type, Profile, Authority, Strategy, and Incarnation Cross.
- **Detailed Data**: Displays detailed information about Gates (including Sexuality, Fear, Love), Lines, Channels, and Centers.
- **Multiple Output Formats**: Supports interactive Table, JSON, and YAML output.
- **Scenario-Based Output**: Split the report into named blocks (`core`, `planets`, `centers`, ...) and choose which ones to render, via presets, CLI flags, or config defaults.
- **Vibrant Terminal UI**: Features a unified color scheme and responsive layout.
- **Font Awesome Support**: Uses Nerd Fonts for rich zodiac and planet symbols.
- **Multi-language Support**: Descriptions available in English (en), Russian (ru), and Spanish (es). Default is Russian.

## Installation

### Prerequisites

1.  **Rust and Cargo**: Ensure you have [Rust](https://rustup.rs/) installed.
2.  **Nerd Font**: For the best experience with icons, install a [Nerd Font](https://www.nerdfonts.com/) (e.g., *JetBrainsMono Nerd Font*, *FiraCode Nerd Font*) and set it as your terminal font.

### Build from Source

```bash
# Clone the repository
git clone https://github.com/nimblemo/human-design-cli.git
cd human-design-cli

# Build the project
cargo build --release
```

The binary will be available at `./target/release/hd-cli`.

## Usage

Calculate a chart by providing the birth date, time, and UTC offset.

### Basic Command

```bash
hd-cli --date 1986-05-19 --time 12:00 --utc +6
```

### Options

| Flag | Short | Description |
| :--- | :--- | :--- |
| `--date` | `-d` | Birth date in `YYYY-MM-DD` format. |
| `--time` | `-t` | Birth time in `HH:MM` format. |
| `--utc` | `-u` | Timezone offset (e.g., `+3`, `-5`, `+5.5`). |
| `--scenarios` | | Comma-separated display scenarios (see below). |
| `--preset` | | Named scenario set: `full`, `short`, `summary`, `business`, `relationships`, `variables`, or a user-defined preset. |
| `--detail` | | Detail level: `detailed` (default) or `compact`. |
| `--short` | | Alias for `--preset short`. |
| `--format` | `-f` | Output format: `table` (default), `json`, `yaml`. |
| `--lang` | `-l` | Language: `ru` (default), `en`, `es`. |
| `--save` | | Save output to file (default filename or custom). |

### Display Scenarios

The report is assembled from independent blocks (scenarios), always rendered in this canonical order:

| Scenario | Content |
| :--- | :--- |
| `core` | Date, Type, Profile, Authority, Strategy, Incarnation Cross |
| `business` | Business keys for active gates |
| `channels` | Active channels |
| `planets` | Combined Design/Personality planet table |
| `gates` | Gate and line descriptions for every planet (text only) |
| `centers` | Centers with normal/distorted behavior |
| `fear` | Fears by gate |
| `sexuality` | Sexuality by gate |
| `love` | Love by gate |
| `variables` | Motivation, Vision, Environment, Diet |
| `circuits` | Circuit scores |

`--detail compact` drops descriptions where they are optional (core, channels, planets, centers, circuits) and skips `gates`.

Built-in presets:

| Preset | Scenarios | Detail |
| :--- | :--- | :--- |
| `full` | all scenarios | detailed |
| `short` | core, channels, planets, centers, fear, sexuality, love | compact |
| `summary` | core | compact |
| `business` | core, business, channels, planets, circuits | detailed |
| `relationships` | core, centers, fear, sexuality, love | detailed |
| `variables` | core, variables | detailed |

JSON and YAML output always contain the full chart; scenarios affect only the table.

### Configuration

Defaults are stored in `config.json` (`%APPDATA%\nimblemo\hd-cli\config\config.json` on Windows, `~/.config/hd-cli/config.json` on Linux/macOS):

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
hd-cli presets list                        # list presets with descriptions
hd-cli config                              # show current defaults
hd-cli config --list-scenarios             # list scenarios and presets
hd-cli config --set-lang en                # change default language
hd-cli config --set-scenarios core,centers # set default scenarios
hd-cli config --set-detail compact         # set default detail level
hd-cli config --set-preset short           # apply a preset as default
```

Priority: CLI flags (`--scenarios` / `--preset` / `--detail`) > config file > built-in defaults.

### Examples

**Concise Table Output:**
```bash
hd-cli -d 1986-05-19 -t 12:00 -u +5 --short
```

**Export to JSON:**
```bash
hd-cli -d 1990-05-15 -t 14:30 -u +3 --format json > chart.json
```

**Save to File:**
```bash
hd-cli -d 1990-05-15 -t 14:30 -u +3 --save my_chart.txt
```

**English Output:**
```bash
hd-cli -d 1990-05-15 -t 14:30 -u +3 --lang en
```

**Selected Scenarios:**
```bash
hd-cli -d 1990-05-15 -t 14:30 -u +3 --scenarios core,channels,centers --detail compact
```

**Preset:**
```bash
hd-cli -d 1990-05-15 -t 14:30 -u +3 --preset business
```

## Project Structure

- `src/main.rs`: Entry point and CLI argument parsing.
- `src/calc.rs`: Core Human Design logic and chart assembly.
- `src/astro_calc.rs`: Astronomical calculations wrapper.
- `src/cli.rs`: Terminal output formatting and UI logic.
- `src/scenario.rs`: Display scenarios, detail levels and presets.
- `src/data/`: Data models and database loading.

## Development

The project automatically downloads the necessary gates database during the build process (`build.rs`).

## Testing & Performance

The project includes a comprehensive suite for verification and performance measurement.

### Unit Tests
Run the standard test suite to verify calculations:
```bash
cargo test
```

### Micro-benchmarking
Measure the performance of core calculation functions using `criterion`:
```bash
cargo bench
```

### Load Testing
Measure total throughput and parallel performance (calculates 10,000+ charts):
```bash
cargo run --example load_test --release
```
Typical performance results:
- **Calculation speed**: ~80-120 µs per chart.
- **Throughput**: ~8,000+ charts/sec (multi-threaded).

## License

MIT
