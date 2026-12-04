use crate::models::HdChart;
use crate::scenario::{DetailLevel, RenderOptions, Scenario};
/// CLI interface: arguments, output formatting
use clap::{Parser, Subcommand, ValueEnum};
use colored::*;
use comfy_table::{
    presets, Attribute, Cell, Color as TableColor, ColumnConstraint, ContentArrangement, Table,
};
use terminal_size::{terminal_size, Width};
use textwrap::Options;

/// Output format
#[derive(Debug, Clone, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    /// Formatted table in terminal
    Table,
    /// JSON format
    Json,
    /// YAML format
    Yaml,
    /// SVG chart drawing
    Svg,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Commands {
    /// Manage configuration
    Config {
        /// Set default language (en, ru, es)
        #[arg(long)]
        set_lang: Option<String>,

        /// Set default display scenarios (comma-separated)
        #[arg(long, value_delimiter = ',', value_enum)]
        set_scenarios: Option<Vec<Scenario>>,

        /// Set default detail level (compact, detailed)
        #[arg(long, value_enum)]
        set_detail: Option<DetailLevel>,

        /// Set default output from a topic (built-in or user-defined)
        #[arg(long = "set-topic")]
        set_topic: Option<String>,

        /// Set the inference device (auto, gpu, cpu)
        #[cfg(feature = "rag")]
        #[arg(long)]
        set_device: Option<String>,

        /// Set the Firecrawl API key used to convert PDF/DOCX/EPUB to Markdown
        #[cfg(feature = "rag")]
        #[arg(long)]
        set_ocr_key: Option<String>,

        /// List available scenarios and topics
        #[arg(long)]
        list_scenarios: bool,
    },

    /// Manage output topics
    Topics {
        /// Action to perform (default: list)
        #[command(subcommand)]
        action: Option<TopicAction>,
    },

    /// Ask a question about the chart using RAG over the knowledge base
    #[cfg(feature = "rag")]
    Ask {
        /// Question in natural language (defaults to the query scenario question)
        question: Option<String>,

        /// Query scenario: reading, career, psyche, genekeys, or a custom one
        #[arg(long, default_value = "reading")]
        query_scenario: String,

        /// Reindex the knowledge base and exit
        #[arg(long)]
        index: bool,

        /// Ignore the embedding cache when reindexing
        #[arg(long)]
        force: bool,

        /// Number of retrieved fragments
        #[arg(long)]
        top_k: Option<usize>,

        /// Answer format
        #[arg(long, value_enum, default_value_t = AnswerFormat::Text)]
        answer_format: AnswerFormat,
    },

    /// Manage the RAG document registry
    #[cfg(feature = "rag")]
    Kb {
        /// Action to perform
        #[command(subcommand)]
        action: KbAction,
    },

    /// Install, inspect or remove the models used by `ask`
    #[cfg(feature = "rag")]
    Models {
        /// Action to perform (default: install)
        #[command(subcommand)]
        action: Option<ModelsAction>,
    },

    /// Internal: background runtime that keeps the inference server warm
    #[cfg(feature = "rag")]
    #[command(name = "__runtime", hide = true)]
    Runtime {
        /// Seconds the runtime stays alive after the last call
        #[arg(long, default_value_t = 1800)]
        keep_alive: u64,
    },
}

/// Knowledge base registry commands.
#[cfg(feature = "rag")]
#[derive(Subcommand, Debug, Clone)]
pub enum KbAction {
    /// Register and index a file or directory; documents stay where they are
    Add {
        /// Source file or directory
        path: String,

        /// Re-convert and refresh the registration
        #[arg(long)]
        force: bool,
    },

    /// List registered documents with their state
    List,

    /// Remove a document from the registry and the index (by id or path)
    Remove {
        /// Document id, absolute path or unique path suffix
        name: String,
    },

    /// Rebuild the embedding index
    Reindex {
        /// Ignore the cache and embed every chunk again
        #[arg(long)]
        force: bool,
    },

    /// Show retrieval results without generating an answer
    Search {
        /// Query text
        query: String,

        /// Number of fragments
        #[arg(long)]
        top_k: Option<usize>,
    },

    /// Check that registered documents are reachable and unchanged
    Verify,

    /// Print the registry and index folder
    Path,
}

/// Model provisioning commands.
#[cfg(feature = "rag")]
#[derive(Subcommand, Debug, Clone)]
pub enum ModelsAction {
    /// Download the embedding model, GGUF checkpoint and llama.cpp build
    Install,
    /// Show which RAG artifacts are installed and how much space they take
    Status,
    /// Stop the background runtime and its llama.cpp server
    Stop,
    /// Delete every downloaded RAG artifact
    Remove,
}

/// Output format of the RAG answer.
#[cfg(feature = "rag")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum AnswerFormat {
    /// Plain text with a sources list
    Text,
    /// JSON with the answer and sources
    Json,
}

#[derive(Subcommand, Debug, Clone)]
pub enum TopicAction {
    /// List available topics with descriptions
    List,
}

/// Human Design CLI — Human Design chart calculation
///
/// Calculates full Human Design chart by date, time of birth
/// and time zone (UTC offset). Supports output in table,
/// JSON, YAML or SVG format.
#[derive(Parser, Debug)]
#[command(name = "astro-hd")]
#[command(version)]
#[command(about = "Human Design CLI — calculate a Human Design chart")]
#[command(
    long_about = "Calculates a full Human Design chart from the birth date, time and UTC offset.\n\nExample:\n  astro-hd --date 1986-05-19 --time 12:00 --utc +6\n  astro-hd --date 1986-05-19 --time 12:00 --utc +6 --format json\n  astro-hd --date 1986-05-19 --time 12:00 --utc +6 --format svg --save chart.svg\n  astro-hd --date 1986-05-19 --time 12:00 --utc +6 --topic core"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Date of birth in [-]YYYY-MM-DD format (e.g. 1986-05-19, -0500-03-15)
    #[arg(short = 'd', long, global = true, allow_hyphen_values = true)]
    pub date: Option<String>,

    /// Time of birth in HH:MM format (e.g. 12:00)
    #[arg(short = 't', long, global = true)]
    pub time: Option<String>,

    /// Time zone as UTC offset (e.g. +3, -5, +5.5)
    #[arg(short = 'u', long, global = true)]
    pub utc: Option<String>,

    /// Output format: table (default), json, yaml, svg
    #[arg(short = 'f', long, default_value = "table")]
    pub format: OutputFormat,

    /// Display scenarios (comma-separated): core, incarnation, centers, channels,
    /// planets, circuits, variables, relationships, business, genekeys, venus
    #[arg(long, value_delimiter = ',', value_enum, global = true)]
    pub scenarios: Option<Vec<Scenario>>,

    /// Output topic: full, core, career, psyche, genekeys, venus, variables
    #[arg(
        long = "topic",
        value_name = "TOPIC",
        conflicts_with = "scenarios",
        global = true
    )]
    pub topic: Option<String>,

    /// Detail level: detailed (default), compact
    #[arg(long, value_enum, global = true)]
    pub detail: Option<DetailLevel>,

    /// Description language (default: en). Determines data file gates_database_{lang}.json
    #[arg(short = 'l', long, global = true)]
    pub lang: Option<String>,

    /// Save output to file. If filename is not specified, it will be generated automatically.
    #[arg(long, num_args(0..=1), default_missing_value = "default")]
    pub save: Option<String>,

    /// Disable interactive paging of long table output
    #[arg(long)]
    pub no_pager: bool,
}

/// Parse date from [-]YYYY-MM-DD string
///
/// A leading `-` denotes a year before the common era in astronomical
/// year numbering: `0000` is 1 BC, `-0001` is 2 BC.
pub fn parse_date(s: &str) -> Result<(i32, u8, u8), String> {
    let (negative, body) = match s.strip_prefix('-') {
        Some(body) => (true, body),
        None => (false, s),
    };

    let mut parts = body.split('-');
    let year_part = parts.next().unwrap_or_default();
    let month_part = parts.next();
    let day_part = parts.next();
    if year_part.is_empty() || month_part.is_none() || day_part.is_none() || parts.next().is_some()
    {
        return Err(rust_i18n::t!(
            "error.parse_date",
            error = format!("'{}'. Expected [-]YYYY-MM-DD", s)
        )
        .to_string());
    }
    let (month_part, day_part) = (month_part.unwrap(), day_part.unwrap());

    let year_abs: i32 = year_part.parse().map_err(|_| {
        rust_i18n::t!(
            "error.parse_date",
            error = format!("Invalid year: '{}'", year_part)
        )
        .to_string()
    })?;
    let year = if negative { -year_abs } else { year_abs };
    if year < i16::MIN as i32 || year > i16::MAX as i32 {
        return Err(rust_i18n::t!(
            "error.parse_date",
            error = format!("Year out of supported range: {}", year)
        )
        .to_string());
    }
    let month: u8 = month_part.parse().map_err(|_| {
        rust_i18n::t!(
            "error.parse_date",
            error = format!("Invalid month: '{}'", month_part)
        )
        .to_string()
    })?;
    let day: u8 = day_part.parse().map_err(|_| {
        rust_i18n::t!(
            "error.parse_date",
            error = format!("Invalid day: '{}'", day_part)
        )
        .to_string()
    })?;

    if !(1..=12).contains(&month) {
        return Err(rust_i18n::t!(
            "error.parse_date",
            error = format!("Month must be 1-12, got: {}", month)
        )
        .to_string());
    }
    if !(1..=31).contains(&day) {
        return Err(rust_i18n::t!(
            "error.parse_date",
            error = format!("Day must be 1-31, got: {}", day)
        )
        .to_string());
    }
    Ok((year, month, day))
}

/// Parse time from HH:MM string
pub fn parse_time(s: &str) -> Result<(u8, u8), String> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 2 {
        return Err(rust_i18n::t!(
            "error.parse_time",
            error = format!("'{}'. Expected HH:MM", s)
        )
        .to_string());
    }
    let hour: u8 = parts[0].parse().map_err(|_| {
        rust_i18n::t!(
            "error.parse_time",
            error = format!("Invalid hour: '{}'", parts[0])
        )
        .to_string()
    })?;
    let min: u8 = parts[1].parse().map_err(|_| {
        rust_i18n::t!(
            "error.parse_time",
            error = format!("Invalid minute: '{}'", parts[1])
        )
        .to_string()
    })?;

    if hour > 23 {
        return Err(rust_i18n::t!(
            "error.parse_time",
            error = format!("Hour must be 0-23, got: {}", hour)
        )
        .to_string());
    }
    if min > 59 {
        return Err(rust_i18n::t!(
            "error.parse_time",
            error = format!("Minute must be 0-59, got: {}", min)
        )
        .to_string());
    }
    Ok((hour, min))
}

/// Parse UTC offset from string (+3, -5, +5.5)
pub fn parse_utc_offset(s: &str) -> Result<f64, String> {
    let s = s.trim();
    let offset: f64 = s.parse().map_err(|_| {
        rust_i18n::t!(
            "error.parse_utc",
            error = format!("'{}'. Expected number, e.g. +3, -5", s)
        )
        .to_string()
    })?;
    if !(-12.0..=14.0).contains(&offset) {
        return Err(rust_i18n::t!(
            "error.parse_utc",
            error = format!("Offset must be -12 to +14, got: {}", offset)
        )
        .to_string());
    }
    Ok(offset)
}

/// Generate chart output string.
///
/// Scenarios affect only the table format; JSON/YAML/SVG always contain the full chart.
pub fn generate_output(
    chart: &HdChart,
    format: &OutputFormat,
    plain: bool,
    options: &RenderOptions,
) -> String {
    match format {
        OutputFormat::Json => serde_json::to_string_pretty(chart).unwrap(),
        OutputFormat::Yaml => serde_yaml::to_string(chart).unwrap(),
        OutputFormat::Svg => crate::svg::render_chart(chart),
        OutputFormat::Table => build_table_string(chart, plain, options),
    }
}

use std::fmt::Write;

/// Output width in columns: the terminal size, or 80 when redirected.
///
/// Without an explicit constraint comfy-table does not wrap long cells and
/// emits rows wider than the screen.
fn output_width() -> u16 {
    match terminal_size() {
        Some((Width(w), _)) => w.max(20),
        None => 80,
    }
}

fn build_table_string(chart: &HdChart, plain: bool, options: &RenderOptions) -> String {
    let mut out = String::new();

    // Disable colors globally for colored if plain=true
    if plain {
        colored::control::set_override(false);
    }

    write_header(&mut out);

    for scenario in options.scenarios.iter() {
        match scenario {
            Scenario::Core => write_main_info(&mut out, chart),
            Scenario::Definition => write_definition(&mut out, chart),
            Scenario::Incarnation => write_incarnation(&mut out, chart, plain, options.detail),
            Scenario::Business => {
                if let Some(ref biz) = chart.business {
                    write_gate_section_items(&mut out, &rust_i18n::t!("cli.section.business"), biz);
                }
            }
            Scenario::Channels => write_channels(&mut out, chart, plain),
            Scenario::Planets => {
                write_planet_table(&mut out, chart, plain);
                if options.detail == DetailLevel::Detailed {
                    write_planet_descriptions(&mut out, chart);
                }
            }
            Scenario::GeneKeys => write_gene_keys(&mut out, chart, plain, options.detail),
            Scenario::Venus => write_venus(&mut out, chart, plain, options.detail),
            Scenario::Centers => write_centers(&mut out, chart, plain),
            Scenario::Relationships => {
                if let Some(ref items) = chart.fear {
                    write_gate_section_items(&mut out, &rust_i18n::t!("cli.section.fear"), items);
                }
                if let Some(ref items) = chart.sexuality {
                    write_gate_section_items(
                        &mut out,
                        &rust_i18n::t!("cli.section.sexuality"),
                        items,
                    );
                }
                if let Some(ref items) = chart.love {
                    write_gate_section_items(&mut out, &rust_i18n::t!("cli.section.love"), items);
                }
            }
            Scenario::Variables => write_variables(&mut out, chart),
            Scenario::Circuits => {
                if let Some(ref scores) = chart.circuit_scores {
                    if !scores.is_empty() {
                        write_circuit_scores_table(
                            &mut out,
                            scores,
                            plain,
                            options.detail == DetailLevel::Detailed,
                        );
                    }
                }
            }
        }
    }

    out
}

fn write_header(out: &mut String) {
    writeln!(
        out,
        "\n{}",
        "═══════════════════════════════════════════════════════════════".truecolor(95, 158, 160)
    )
    .unwrap();
    writeln!(
        out,
        "      {}",
        rust_i18n::t!("cli.header").truecolor(255, 255, 255).bold()
    )
    .unwrap();
    writeln!(
        out,
        "{}",
        "═══════════════════════════════════════════════════════════════".truecolor(95, 158, 160)
    )
    .unwrap();
}

fn write_main_info(out: &mut String, chart: &HdChart) {
    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.main_info")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    writeln!(out).unwrap(); // Spacing

    let label_color = |s: &str| s.truecolor(255, 160, 122); // Soft Coral
    let value_color = |s: &str| s.truecolor(255, 215, 0); // Gold
    let desc_color = colored::Color::TrueColor {
        r: 230,
        g: 228,
        b: 208,
    }; // Beige

    writeln!(
        out,
        "  {} {} {} UTC{}",
        label_color(&rust_i18n::t!("cli.label.date")),
        value_color(&chart.birth_date),
        value_color(&chart.birth_time),
        value_color(&format!("{:+}", chart.utc_offset))
    )
    .unwrap();
    writeln!(out).unwrap(); // Empty line after Date for spacing

    writeln!(
        out,
        "  {} {}",
        label_color(&rust_i18n::t!("cli.label.type")),
        value_color(&chart.hd_type).bold()
    )
    .unwrap();
    if let Some(ref desc) = chart.type_description {
        write_wrapped(out, desc, 4, Some(desc_color), false);
    }
    if let Some(ref signature) = chart.type_signature {
        writeln!(
            out,
            "    {} {}",
            label_color(&rust_i18n::t!("cli.label.signature")),
            signature
        )
        .unwrap();
    }
    if let Some(ref not_self) = chart.type_not_self {
        writeln!(
            out,
            "    {} {}",
            label_color(&rust_i18n::t!("cli.label.not_self")),
            not_self
        )
        .unwrap();
    }
    if let Some(ref aura) = chart.type_aura {
        writeln!(
            out,
            "    {} {}",
            label_color(&rust_i18n::t!("cli.label.aura")),
            aura
        )
        .unwrap();
    }
    if let Some(ref share) = chart.type_population {
        writeln!(
            out,
            "    {} {}",
            label_color(&rust_i18n::t!("cli.label.population")),
            share
        )
        .unwrap();
    }
    writeln!(out).unwrap(); // Empty line after item

    writeln!(
        out,
        "  {} {}",
        label_color(&rust_i18n::t!("cli.label.profile")),
        value_color(&chart.profile).bold()
    )
    .unwrap();
    if let Some(ref desc) = chart.profile_description {
        write_wrapped(out, desc, 4, Some(desc_color), false);
    }
    if let Some(ref lines) = chart.profile_lines {
        for line in lines {
            let side = if line.side == "personality" {
                rust_i18n::t!("cli.label.personality_side")
            } else {
                rust_i18n::t!("cli.label.design_side")
            };
            let mut text = format!(
                "{} {} ({})",
                rust_i18n::t!("cli.label.line"),
                line.line,
                side
            );
            if !line.name.is_empty() {
                text.push_str(&format!(": {}", line.name));
            }
            if let Some(ref theme) = line.theme {
                text.push_str(&format!(" — {}", theme));
            }
            writeln!(out, "    {}", text).unwrap();
        }
    }
    writeln!(out).unwrap(); // Empty line after item

    writeln!(
        out,
        "  {} {}",
        label_color(&rust_i18n::t!("cli.label.authority")),
        value_color(&chart.authority).bold()
    )
    .unwrap();
    if let Some(ref desc) = chart.authority_description {
        write_wrapped(out, desc, 4, Some(desc_color), false);
    }
    if let Some(ref timeframe) = chart.authority_timeframe {
        writeln!(
            out,
            "    {} {}",
            label_color(&rust_i18n::t!("cli.label.timeframe")),
            timeframe
        )
        .unwrap();
    }
    if let Some(ref questions) = chart.authority_questions {
        for question in questions {
            writeln!(
                out,
                "    {}: {}",
                label_color(&rust_i18n::t!("cli.label.question")),
                question
            )
            .unwrap();
        }
    }
    if let Some(ref avoid) = chart.authority_avoid {
        writeln!(
            out,
            "    {} {}",
            label_color(&rust_i18n::t!("cli.label.avoid")),
            avoid
        )
        .unwrap();
    }
    writeln!(out).unwrap(); // Empty line after item

    writeln!(
        out,
        "  {} {}",
        label_color(&rust_i18n::t!("cli.label.strategy")),
        value_color(&chart.strategy).bold()
    )
    .unwrap();
    if let Some(ref desc) = chart.strategy_description {
        write_wrapped(out, desc, 4, Some(desc_color), false);
    }
    writeln!(out).unwrap(); // Empty line after item
}

fn write_definition(out: &mut String, chart: &HdChart) {
    let Some(definition) = chart.definition.as_ref() else {
        return;
    };

    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.definition")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    writeln!(out).unwrap();

    let label_color = |s: &str| s.truecolor(255, 160, 122);
    let value_color = |s: &str| s.truecolor(255, 215, 0);
    let desc_color = colored::Color::TrueColor {
        r: 230,
        g: 228,
        b: 208,
    };

    writeln!(
        out,
        "  {} {}",
        label_color(&rust_i18n::t!("cli.label.definition")),
        value_color(&definition.name).bold()
    )
    .unwrap();
    if let Some(ref desc) = definition.description {
        write_wrapped(out, desc, 4, Some(desc_color), false);
    }

    if !definition.groups.is_empty() {
        writeln!(out).unwrap();
        writeln!(out, "  {}", label_color(&rust_i18n::t!("cli.label.groups"))).unwrap();
        for group in &definition.groups {
            writeln!(
                out,
                "    {} #{}: {}",
                rust_i18n::t!("cli.label.group"),
                group.index + 1,
                value_color(&group.centers.join(", "))
            )
            .unwrap();
            if !group.gates.is_empty() {
                writeln!(
                    out,
                    "        {}: {}",
                    rust_i18n::t!("cli.label.gates"),
                    join_gates(&group.gates)
                )
                .unwrap();
            }
            if !group.channels.is_empty() {
                writeln!(
                    out,
                    "        {}: {}",
                    rust_i18n::t!("cli.label.channels"),
                    group.channels.join(", ")
                )
                .unwrap();
            }
        }
    }

    if !definition.bridges.is_empty() {
        writeln!(out).unwrap();
        writeln!(
            out,
            "  {}",
            label_color(&rust_i18n::t!("cli.label.bridges"))
        )
        .unwrap();
        for bridge in &definition.bridges {
            let mut line = format!(
                "    {} ({}) ↔ {} ({}): {} {}",
                bridge.gate,
                bridge.center,
                bridge.partner_gate,
                bridge.partner_center,
                rust_i18n::t!("cli.label.channel"),
                bridge.channel
            );
            if bridge.channel_name != bridge.channel {
                line.push_str(&format!(" «{}»", bridge.channel_name));
            }
            if let Some((a, b)) = bridge.connects_groups {
                line.push_str(&format!(
                    " — {} #{} ↔ #{}",
                    rust_i18n::t!("cli.label.connects_groups"),
                    a + 1,
                    b + 1
                ));
            }
            writeln!(out, "{}", line).unwrap();
        }
    }

    if !definition.hanging_gates.is_empty() {
        writeln!(out).unwrap();
        writeln!(
            out,
            "  {}",
            label_color(&rust_i18n::t!("cli.label.electromagnetic"))
        )
        .unwrap();
        for hanging in &definition.hanging_gates {
            let mut line = format!(
                "    {} ({}) ↔ {} ({}): {} {}",
                hanging.gate,
                hanging.center,
                hanging.partner_gate,
                hanging.partner_center,
                rust_i18n::t!("cli.label.channel"),
                hanging.channel
            );
            if hanging.channel_name != hanging.channel {
                line.push_str(&format!(" «{}»", hanging.channel_name));
            }
            writeln!(out, "{}", line).unwrap();
        }
    }
}

fn join_gates(gates: &[u8]) -> String {
    gates
        .iter()
        .map(|gate| gate.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn write_channels(out: &mut String, chart: &HdChart, plain: bool) {
    if chart.channels.is_empty() {
        return;
    }

    let add_style = |cell: Cell, color: TableColor, bold: bool| -> Cell {
        if plain {
            cell
        } else {
            let mut c = cell.fg(color);
            if bold {
                c = c.add_attribute(Attribute::Bold);
            }
            c
        }
    };

    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.channels")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    writeln!(out).unwrap(); // Blank line

    let has_descriptions = chart.channels.iter().any(|ch| ch.description.is_some());

    let mut table = Table::new();
    table
        .load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_width(output_width());

    let header_style = |label: &str| {
        add_style(
            Cell::new(label),
            TableColor::Rgb {
                r: 255,
                g: 160,
                b: 122,
            },
            true,
        )
    };

    let mut headers = vec![
        header_style(&rust_i18n::t!("cli.label.channel")),
        header_style(&rust_i18n::t!("cli.label.name")),
        header_style(&rust_i18n::t!("cli.label.centers")),
        header_style(&rust_i18n::t!("cli.label.circuit")),
    ];
    if has_descriptions {
        headers.push(header_style(&rust_i18n::t!("cli.label.description")));
    }
    table.set_header(headers);

    for ch in &chart.channels {
        let centers = format!("{} → {}", ch.center_a, ch.center_b);
        let circuit = match (ch.circuit.as_deref(), ch.sub_circuit.as_deref()) {
            (Some(circuit), Some(sub)) => format!("{} / {}", circuit, sub),
            (Some(circuit), None) => circuit.to_string(),
            _ => "—".to_string(),
        };

        let mut row = vec![
            add_style(
                Cell::new(&ch.key),
                TableColor::Rgb {
                    r: 95,
                    g: 158,
                    b: 160,
                },
                false,
            ),
            add_style(
                Cell::new(&ch.name),
                TableColor::Rgb {
                    r: 255,
                    g: 215,
                    b: 0,
                },
                true,
            ), // Gold
            add_style(
                Cell::new(&centers),
                TableColor::Rgb {
                    r: 230,
                    g: 228,
                    b: 208,
                },
                false,
            ),
            add_style(
                Cell::new(&circuit),
                TableColor::Rgb {
                    r: 230,
                    g: 228,
                    b: 208,
                },
                false,
            ),
        ];
        if has_descriptions {
            let desc = ch.description.clone().unwrap_or_default();
            row.push(add_style(
                Cell::new(&desc),
                TableColor::Rgb {
                    r: 230,
                    g: 228,
                    b: 208,
                },
                false,
            ));
        }
        table.add_row(row);
    }
    writeln!(out, "{}", table).unwrap();
}

fn write_centers(out: &mut String, chart: &HdChart, plain: bool) {
    let add_style = |cell: Cell, color: TableColor, bold: bool| -> Cell {
        if plain {
            cell
        } else {
            let mut c = cell.fg(color);
            if bold {
                c = c.add_attribute(Attribute::Bold);
            }
            c
        }
    };

    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.centers")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    writeln!(out).unwrap(); // Spacing

    let mut table = Table::new();
    table
        .load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_width(output_width());

    let has_descriptions = chart
        .centers
        .iter()
        .any(|c| c.description.is_some() || c.behavior_normal.is_some());

    let header_style = |label: &str| {
        add_style(
            Cell::new(label),
            TableColor::Rgb {
                r: 255,
                g: 160,
                b: 122,
            },
            true,
        )
    };

    let mut headers = vec![
        header_style(&rust_i18n::t!("cli.label.center")),
        header_style(&rust_i18n::t!("cli.label.status")),
        header_style(&rust_i18n::t!("cli.label.gates")),
        header_style(&rust_i18n::t!("cli.label.channels")),
    ];
    if has_descriptions {
        headers.push(header_style(&rust_i18n::t!("cli.label.description")));
    }
    table.set_header(headers);

    for center in &chart.centers {
        let mut status = if center.defined {
            format!("● {}", rust_i18n::t!("cli.label.defined"))
        } else {
            format!("○ {}", rust_i18n::t!("cli.label.open"))
        };
        if let Some(group) = center.definition_group {
            status.push_str(&format!(" · #{}", group + 1));
        }
        let color = if center.defined {
            TableColor::Rgb {
                r: 255,
                g: 215,
                b: 0,
            }
        } else {
            TableColor::DarkGrey
        }; // Gold for defined

        let description_color = TableColor::Rgb {
            r: 230,
            g: 228,
            b: 208,
        };
        let gates = if center.gates.is_empty() {
            "—".to_string()
        } else {
            join_gates(&center.gates)
        };
        let channels = if center.channels.is_empty() {
            "—".to_string()
        } else {
            center.channels.join(", ")
        };

        let mut row = vec![
            add_style(Cell::new(&center.name), color, true),
            add_style(Cell::new(&status), color, false),
            add_style(Cell::new(&gates), description_color, false),
            add_style(Cell::new(&channels), description_color, false),
        ];

        if has_descriptions {
            let mut parts = Vec::new();
            if let Some(ref desc) = center.description {
                parts.push(desc.clone());
            }

            let mut meta = Vec::new();
            if let Some(ref center_type) = center.center_type {
                meta.push(format!(
                    "{}: {}",
                    rust_i18n::t!("cli.label.center_type"),
                    center_type
                ));
            }
            if let Some(ref biology) = center.biology {
                meta.push(format!(
                    "{}: {}",
                    rust_i18n::t!("cli.label.biology"),
                    biology
                ));
            }
            if !meta.is_empty() {
                parts.push(meta.join(" · "));
            }

            let meaning = if center.defined {
                center.defined_meaning.as_ref()
            } else {
                center.open_meaning.as_ref()
            };
            if let Some(meaning) = meaning {
                parts.push(meaning.clone());
            }
            if let Some(ref not_self) = center.not_self {
                parts.push(format!(
                    "{}: {}",
                    rust_i18n::t!("cli.label.not_self"),
                    not_self
                ));
            }
            if let Some(ref norm) = center.behavior_normal {
                parts.push(norm.clone());
            }
            if let Some(ref dist) = center.behavior_distorted {
                parts.push(dist.clone());
            }
            row.push(add_style(
                Cell::new(parts.join("\n\n")),
                description_color,
                false,
            ));
        }

        table.add_row(row);
    }
    writeln!(out, "{}", table).unwrap();
}

fn write_variables(out: &mut String, chart: &HdChart) {
    let has_extra = chart.motivation.is_some()
        || chart.environment.is_some()
        || chart.diet.is_some()
        || chart.vision.is_some();

    if !has_extra {
        return;
    }

    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.extra")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    writeln!(out).unwrap(); // Spacing

    if let Some(ref m) = chart.motivation {
        write_info_items(out, &rust_i18n::t!("cli.label.motivation"), m);
    }
    if let Some(ref v) = chart.vision {
        write_info_items(out, &rust_i18n::t!("cli.label.vision"), v);
    }
    if let Some(ref e) = chart.environment {
        write_info_items(out, &rust_i18n::t!("cli.label.environment"), e);
    }
    if let Some(ref d) = chart.diet {
        write_info_items(out, &rust_i18n::t!("cli.label.diet"), d);
    }
}

fn write_info_items(out: &mut String, title: &str, items: &[crate::models::InfoItem]) {
    writeln!(out, "  {}", title.truecolor(255, 215, 0)).unwrap(); // Gold Title

    let label_color = colored::Color::TrueColor {
        r: 255,
        g: 160,
        b: 122,
    };
    let desc_color = colored::Color::TrueColor {
        r: 230,
        g: 228,
        b: 208,
    };

    for item in items {
        writeln!(out, "    {}", item.label.color(label_color)).unwrap();
        if !item.description.is_empty() {
            write_wrapped(out, &item.description, 6, Some(desc_color), false);
        }
    }
}

fn write_planet_table(out: &mut String, chart: &HdChart, plain: bool) {
    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.planets")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();

    let tc_label = TableColor::Rgb {
        r: 255,
        g: 160,
        b: 122,
    };
    let tc_white = TableColor::White;

    let add_style = |cell: Cell, color: TableColor, bold: bool| -> Cell {
        if plain {
            cell
        } else {
            let mut c = cell.fg(color);
            if bold {
                c = c.add_attribute(Attribute::Bold);
            }
            c
        }
    };

    let mut table = Table::new();
    table
        .load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_width(output_width())
        .set_header(vec![
            add_style(
                Cell::new(&rust_i18n::t!("planet.name_header")),
                tc_label,
                true,
            ), // "Planet"
            add_style(
                Cell::new(format!(
                    "{}.{}",
                    rust_i18n::t!("cli.label.gate"),
                    rust_i18n::t!("cli.label.line")
                )),
                tc_label,
                true,
            ),
            add_style(Cell::new(&rust_i18n::t!("cli.label.sign")), tc_label, true),
            add_style(Cell::new(&rust_i18n::t!("cli.label.sign")), tc_label, true),
            add_style(
                Cell::new(format!(
                    "{}.{}",
                    rust_i18n::t!("cli.label.gate"),
                    rust_i18n::t!("cli.label.line")
                )),
                tc_label,
                true,
            ),
            add_style(
                Cell::new(&rust_i18n::t!("planet.name_header")),
                tc_label,
                true,
            ),
        ]);

    // Set minimum width for Sign columns (index 2 and 3) to prevent squashing
    let min_sign_width = ColumnConstraint::LowerBoundary(comfy_table::Width::Fixed(15));
    if let Some(col) = table.column_mut(2) {
        col.set_constraint(min_sign_width);
    }
    if let Some(col) = table.column_mut(3) {
        col.set_constraint(min_sign_width);
    }

    for (des, pers) in chart.design.iter().zip(chart.personality.iter()) {
        let des_sign = format!("{} {:.2}°", des.zodiac_symbol, des.zodiac_degree);
        let pers_sign = format!("{} {:.2}°", pers.zodiac_symbol, pers.zodiac_degree);

        let des_gate_line = format!("{}.{}", des.gate, des.line);
        let pers_gate_line = format!("{}.{}", pers.gate, pers.line);

        table.add_row(vec![
            add_style(
                Cell::new(format!("{} {}", des.planet_symbol, des.planet)),
                tc_label,
                false,
            ),
            add_style(Cell::new(&des_gate_line), tc_label, true),
            add_style(Cell::new(&des_sign), tc_label, false),
            add_style(Cell::new(&pers_sign), tc_white, false),
            add_style(Cell::new(&pers_gate_line), tc_white, true),
            add_style(
                Cell::new(format!("{} {}", pers.planet_symbol, pers.planet)),
                tc_white,
                false,
            ),
        ]);
    }

    writeln!(out, "{}", table).unwrap();
}

fn write_planet_descriptions(out: &mut String, chart: &HdChart) {
    // Output descriptions (Design + Personality) - only if descriptions exist
    let has_descriptions = chart
        .personality
        .iter()
        .any(|p| p.gate_description.is_some());

    if !has_descriptions {
        return;
    }

    let has_planet_meanings = chart.personality.iter().any(|p| p.planet_meaning.is_some());
    if has_planet_meanings {
        writeln!(
            out,
            "\n{}",
            rust_i18n::t!("cli.section.planet_roles")
                .truecolor(95, 158, 160)
                .bold()
        )
        .unwrap();
        writeln!(out).unwrap();
        for position in &chart.personality {
            if let Some(ref meaning) = position.planet_meaning {
                writeln!(
                    out,
                    "  {} {} — {}",
                    position.planet_symbol, position.planet, meaning
                )
                .unwrap();
            }
        }
    }

    let term_width = output_width() as usize;

    // Standardized Headers
    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.personality")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    // Removed extra newline here
    write_descriptions(out, &chart.personality, term_width);

    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.design")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    // Removed extra newline here
    write_descriptions(out, &chart.design, term_width);
}

fn write_gene_keys(out: &mut String, chart: &HdChart, plain: bool, detail: DetailLevel) {
    let keys = match chart.gene_keys {
        Some(ref keys) if !keys.is_empty() => keys,
        _ => return,
    };

    let add_style = |cell: Cell, color: TableColor, bold: bool| -> Cell {
        if plain {
            cell
        } else {
            let mut c = cell.fg(color);
            if bold {
                c = c.add_attribute(Attribute::Bold);
            }
            c
        }
    };

    let tc_coral = TableColor::Rgb {
        r: 255,
        g: 160,
        b: 122,
    };
    let tc_gold = TableColor::Rgb {
        r: 255,
        g: 215,
        b: 0,
    };
    let tc_teal = TableColor::Rgb {
        r: 95,
        g: 158,
        b: 160,
    };
    let tc_beige = TableColor::Rgb {
        r: 230,
        g: 228,
        b: 208,
    };

    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.genekeys")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    writeln!(out).unwrap();

    let mut table = Table::new();
    table
        .load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_width(output_width())
        .set_header(vec![
            add_style(
                Cell::new(rust_i18n::t!("cli.label.gene_key").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.name").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.planet").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.shadow").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.gift").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.siddhi").as_ref()),
                tc_coral,
                true,
            ),
        ]);

    let placeholder = "—".to_string();
    for gk in keys {
        let shadow = gk
            .shadow
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| placeholder.clone());
        let gift = gk
            .gift
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| placeholder.clone());
        let siddhi = gk
            .siddhi
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| placeholder.clone());
        let planet = match (&gk.planet_symbol, &gk.planet) {
            (Some(symbol), Some(name)) => format!("{} {}", symbol, name),
            _ => placeholder.clone(),
        };

        table.add_row(vec![
            add_style(Cell::new(gk.key.to_string()), tc_gold, true),
            add_style(Cell::new(&gk.name), tc_teal, false),
            add_style(Cell::new(&planet), tc_teal, false),
            add_style(Cell::new(&shadow), tc_beige, false),
            add_style(Cell::new(&gift), tc_beige, false),
            add_style(Cell::new(&siddhi), tc_beige, false),
        ]);
    }
    writeln!(out, "{}", table).unwrap();

    if detail != DetailLevel::Detailed {
        return;
    }

    let gold = colored::Color::TrueColor {
        r: 255,
        g: 215,
        b: 0,
    };
    let coral = colored::Color::TrueColor {
        r: 255,
        g: 160,
        b: 122,
    };
    let teal = colored::Color::TrueColor {
        r: 95,
        g: 158,
        b: 160,
    };
    let beige = colored::Color::TrueColor {
        r: 230,
        g: 228,
        b: 208,
    };

    for gk in keys {
        let mut title = format!(
            "{} {}: {}",
            rust_i18n::t!("cli.label.gene_key"),
            gk.key,
            gk.name
        );
        if let Some(partner) = gk.partner {
            title.push_str(&format!(
                " ({}: {})",
                rust_i18n::t!("cli.label.partner"),
                partner
            ));
        }
        if let Some(planet) = &gk.planet {
            let planet_label = match &gk.planet_symbol {
                Some(symbol) => format!("{} {}", symbol, planet),
                None => planet.clone(),
            };
            title.push_str(&format!(" · {}", planet_label));
        }
        writeln!(out, "\n  {}", title.color(gold).bold()).unwrap();

        write_gene_key_shadow(out, gk.shadow.as_ref(), 4, coral, teal, beige);
        write_gene_key_aspect(
            out,
            &rust_i18n::t!("cli.label.gift"),
            gk.gift.as_ref(),
            4,
            teal,
            beige,
        );
        write_gene_key_aspect(
            out,
            &rust_i18n::t!("cli.label.siddhi"),
            gk.siddhi.as_ref(),
            4,
            gold,
            beige,
        );
    }
}

fn write_gene_key_shadow(
    out: &mut String,
    shadow: Option<&crate::models::GeneKeyShadow>,
    indent: usize,
    label_color: colored::Color,
    sub_label_color: colored::Color,
    desc_color: colored::Color,
) {
    let Some(shadow) = shadow else {
        return;
    };

    writeln!(
        out,
        "{}{}",
        " ".repeat(indent),
        format!("{}: {}", rust_i18n::t!("cli.label.shadow"), shadow.name)
            .color(label_color)
            .bold()
    )
    .unwrap();
    if let Some(ref desc) = shadow.description {
        if !desc.is_empty() {
            write_wrapped(out, desc, indent + 2, Some(desc_color), false);
        }
    }

    for (label_key, aspect) in [
        ("cli.label.suppressed", shadow.suppressed.as_ref()),
        ("cli.label.reactive", shadow.reactive.as_ref()),
    ] {
        if let Some(aspect) = aspect {
            writeln!(
                out,
                "{}{}",
                " ".repeat(indent + 2),
                format!("{}: {}", rust_i18n::t!(label_key), aspect.name)
                    .color(sub_label_color)
                    .bold()
            )
            .unwrap();
            if let Some(ref desc) = aspect.description {
                if !desc.is_empty() {
                    write_wrapped(out, desc, indent + 4, Some(desc_color), false);
                }
            }
        }
    }
}

fn write_gene_key_aspect(
    out: &mut String,
    label: &str,
    aspect: Option<&crate::models::GeneKeyAspect>,
    indent: usize,
    label_color: colored::Color,
    desc_color: colored::Color,
) {
    let Some(aspect) = aspect else {
        return;
    };

    writeln!(
        out,
        "{}{}",
        " ".repeat(indent),
        format!("{}: {}", label, aspect.name)
            .color(label_color)
            .bold()
    )
    .unwrap();
    if let Some(ref desc) = aspect.description {
        if !desc.is_empty() {
            write_wrapped(out, desc, indent + 2, Some(desc_color), false);
        }
    }
}

fn side_label(side: &str) -> String {
    match side {
        "personality" => rust_i18n::t!("cli.label.personality").to_string(),
        "design" => rust_i18n::t!("cli.label.design").to_string(),
        other => other.to_string(),
    }
}

fn write_incarnation(out: &mut String, chart: &HdChart, plain: bool, detail: DetailLevel) {
    let gates = match chart.incarnation_gates {
        Some(ref gates) if !gates.is_empty() => gates,
        _ => return,
    };

    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.incarnation")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    writeln!(out).unwrap();

    let label_color = |s: &str| s.truecolor(255, 160, 122); // Soft Coral
    let value_color = |s: &str| s.truecolor(255, 215, 0); // Gold
    let beige = colored::Color::TrueColor {
        r: 230,
        g: 228,
        b: 208,
    };

    writeln!(
        out,
        "  {} {}",
        label_color(&rust_i18n::t!("cli.label.cross")),
        value_color(&chart.incarnation_cross).bold()
    )
    .unwrap();

    if detail == DetailLevel::Detailed {
        if let Some(ref desc) = chart.cross_description {
            if !desc.is_empty() {
                write_wrapped(out, desc, 4, Some(beige), false);
            }
        }
    }

    writeln!(out).unwrap();

    let add_style = |cell: Cell, color: TableColor, bold: bool| -> Cell {
        if plain {
            cell
        } else {
            let mut c = cell.fg(color);
            if bold {
                c = c.add_attribute(Attribute::Bold);
            }
            c
        }
    };

    let tc_coral = TableColor::Rgb {
        r: 255,
        g: 160,
        b: 122,
    };
    let tc_gold = TableColor::Rgb {
        r: 255,
        g: 215,
        b: 0,
    };
    let tc_teal = TableColor::Rgb {
        r: 95,
        g: 158,
        b: 160,
    };
    let tc_beige = TableColor::Rgb {
        r: 230,
        g: 228,
        b: 208,
    };

    let mut table = Table::new();
    table
        .load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_width(output_width())
        .set_header(vec![
            add_style(
                Cell::new(rust_i18n::t!("planet.name_header").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(format!(
                    "{}.{}",
                    rust_i18n::t!("cli.label.gate"),
                    rust_i18n::t!("cli.label.line")
                )),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.name").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.shadow").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.gift").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.siddhi").as_ref()),
                tc_coral,
                true,
            ),
        ]);

    let placeholder = "—".to_string();
    for gate in gates {
        let shadow = gate
            .gene_key
            .as_ref()
            .and_then(|gk| gk.shadow.as_ref())
            .map(|s| s.name.clone())
            .unwrap_or_else(|| placeholder.clone());
        let gift = gate
            .gene_key
            .as_ref()
            .and_then(|gk| gk.gift.as_ref())
            .map(|a| a.name.clone())
            .unwrap_or_else(|| placeholder.clone());
        let siddhi = gate
            .gene_key
            .as_ref()
            .and_then(|gk| gk.siddhi.as_ref())
            .map(|a| a.name.clone())
            .unwrap_or_else(|| placeholder.clone());

        table.add_row(vec![
            add_style(
                Cell::new(format!(
                    "{} {} · {}",
                    gate.planet_symbol,
                    gate.planet,
                    side_label(&gate.side)
                )),
                tc_coral,
                false,
            ),
            add_style(
                Cell::new(format!("{}.{}", gate.gate, gate.line)),
                tc_gold,
                true,
            ),
            add_style(
                Cell::new(gate.gate_name.as_deref().unwrap_or("")),
                tc_teal,
                false,
            ),
            add_style(Cell::new(&shadow), tc_beige, false),
            add_style(Cell::new(&gift), tc_beige, false),
            add_style(Cell::new(&siddhi), tc_beige, false),
        ]);
    }
    writeln!(out, "{}", table).unwrap();

    if detail != DetailLevel::Detailed {
        return;
    }

    let gold = colored::Color::TrueColor {
        r: 255,
        g: 215,
        b: 0,
    };
    let coral = colored::Color::TrueColor {
        r: 255,
        g: 160,
        b: 122,
    };
    let teal = colored::Color::TrueColor {
        r: 95,
        g: 158,
        b: 160,
    };

    for gate in gates {
        let mut title = format!(
            "{} {} ({}) — {} {}.{}",
            gate.planet_symbol,
            gate.planet,
            side_label(&gate.side),
            rust_i18n::t!("cli.label.gate"),
            gate.gate,
            gate.line
        );
        if let Some(ref name) = gate.gate_name {
            if !name.is_empty() {
                title.push_str(&format!(": {}", name));
            }
        }
        writeln!(out, "\n  {}", title.color(gold).bold()).unwrap();

        if let Some(ref desc) = gate.gate_description {
            if !desc.is_empty() {
                write_wrapped(out, desc, 4, Some(beige), false);
            }
        }

        if let Some(ref gk) = gate.gene_key {
            writeln!(
                out,
                "    {}",
                format!(
                    "{} {}: {}",
                    rust_i18n::t!("cli.label.gene_key"),
                    gk.key,
                    gk.name
                )
                .color(gold)
                .bold()
            )
            .unwrap();
            write_gene_key_shadow(out, gk.shadow.as_ref(), 6, coral, teal, beige);
            write_gene_key_aspect(
                out,
                &rust_i18n::t!("cli.label.gift"),
                gk.gift.as_ref(),
                6,
                teal,
                beige,
            );
            write_gene_key_aspect(
                out,
                &rust_i18n::t!("cli.label.siddhi"),
                gk.siddhi.as_ref(),
                6,
                gold,
                beige,
            );
        }
    }
}

fn write_descriptions(
    out: &mut String,
    data: &[crate::models::PlanetPosition],
    _term_width: usize,
) {
    let desc_color = colored::Color::TrueColor {
        r: 230,
        g: 228,
        b: 208,
    }; // Beige
    let label_color = colored::Color::TrueColor {
        r: 255,
        g: 160,
        b: 122,
    }; // Soft Coral
    let value_color = colored::Color::TrueColor {
        r: 255,
        g: 215,
        b: 0,
    }; // Gold

    for p in data {
        if let (Some(g_desc), Some(l_desc)) = (&p.gate_description, &p.line_description) {
            let gate_hdr_txt = if let Some(g_name) = &p.gate_name {
                format!("{} {}: {}", rust_i18n::t!("cli.label.gate"), p.gate, g_name)
            } else {
                format!("{} {}", rust_i18n::t!("cli.label.gate"), p.gate)
            };

            // Header for Gate
            writeln!(
                out,
                "\n  {} - {}",
                format!("{} {}", p.planet_symbol, p.planet)
                    .color(label_color)
                    .bold(),
                gate_hdr_txt.color(value_color).bold()
            )
            .unwrap();
            write_wrapped(out, g_desc, 4, Some(desc_color), false);

            // Header for Line (Label/Gold/Bold)
            writeln!(
                out,
                "    {}",
                format!("{} {}:", rust_i18n::t!("cli.label.line"), p.line)
                    .color(label_color)
                    .bold()
            )
            .unwrap();
            write_wrapped(out, l_desc, 6, Some(desc_color), false);
        }
    }
}

fn write_gate_section_items(out: &mut String, title: &str, items: &[crate::models::InfoItem]) {
    writeln!(out, "\n{}", title.truecolor(95, 158, 160).bold()).unwrap();
    writeln!(out).unwrap(); // Spacing

    let desc_color = colored::Color::TrueColor {
        r: 230,
        g: 228,
        b: 208,
    }; // Beige
    let label_color = colored::Color::TrueColor {
        r: 255,
        g: 160,
        b: 122,
    }; // Soft Coral
    let value_color = colored::Color::TrueColor {
        r: 255,
        g: 215,
        b: 0,
    }; // Gold

    for item in items {
        if let (Some(planets), Some(gate_id), Some(gate_name)) =
            (&item.planets, item.gate_id, &item.gate_name)
        {
            // New Format: Planet - Gate
            // "☉ Sun, ⊕ Earth - Gate 5: Name"
            let mut planets_vec: Vec<_> = planets.iter().collect();
            planets_vec.sort();

            let planets_str = planets_vec
                .iter()
                .map(|p| format!("{} {}", p.symbol, p.name))
                .collect::<Vec<_>>()
                .join(", ");

            let gate_part = format!(
                "{} {}: {}",
                rust_i18n::t!("cli.label.gate"),
                gate_id,
                gate_name
            );

            writeln!(
                out,
                "  {} - {}",
                planets_str.color(label_color).bold(),
                gate_part.color(value_color).bold()
            )
            .unwrap();
            write_wrapped(out, &item.description, 4, Some(desc_color), false);
        } else {
            // Fallback / Standard InfoItem
            writeln!(out, "  {}", item.label.truecolor(255, 160, 122)).unwrap();
            write_wrapped(out, &item.description, 4, Some(desc_color), false);
        }
    }
}

fn write_wrapped(
    out: &mut String,
    text: &str,
    indent: usize,
    color: Option<colored::Color>,
    dimmed: bool,
) {
    let width = output_width() as usize;

    let indent_str = " ".repeat(indent);
    let options = Options::new(width)
        .initial_indent(&indent_str)
        .subsequent_indent(&indent_str);

    // Descriptions may contain paragraph breaks (`\n\n`) from the database.
    // Collapse all whitespace runs so the text flows without empty lines.
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let wrapped = textwrap::fill(&normalized, &options);

    let mut style = if let Some(c) = color {
        wrapped.color(c)
    } else {
        wrapped.normal()
    };

    if dimmed {
        style = style.dimmed();
    }

    writeln!(out, "{}", style).unwrap();
}

fn write_venus(out: &mut String, chart: &HdChart, plain: bool, detail: DetailLevel) {
    let Some(ref venus) = chart.venus else {
        return;
    };

    let add_style = |cell: Cell, color: TableColor, bold: bool| -> Cell {
        if plain {
            cell
        } else {
            let mut c = cell.fg(color);
            if bold {
                c = c.add_attribute(Attribute::Bold);
            }
            c
        }
    };

    let tc_coral = TableColor::Rgb {
        r: 255,
        g: 160,
        b: 122,
    };
    let tc_gold = TableColor::Rgb {
        r: 255,
        g: 215,
        b: 0,
    };
    let tc_teal = TableColor::Rgb {
        r: 95,
        g: 158,
        b: 160,
    };
    let tc_beige = TableColor::Rgb {
        r: 230,
        g: 228,
        b: 208,
    };

    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.venus")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    writeln!(out).unwrap();

    // ── Six spheres ────────────────────────────────────────────────────
    let mut spheres_table = Table::new();
    spheres_table
        .load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_width(output_width())
        .set_header(vec![
            add_style(
                Cell::new(rust_i18n::t!("cli.label.sphere").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.planet").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(format!(
                    "{}.{}",
                    rust_i18n::t!("cli.label.gate"),
                    rust_i18n::t!("cli.label.line")
                )),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.line").as_ref()),
                tc_coral,
                true,
            ),
        ]);

    for sphere in &venus.spheres {
        spheres_table.add_row(vec![
            add_style(Cell::new(&sphere.name), tc_gold, true),
            add_style(
                Cell::new(format!(
                    "{} {} · {}",
                    sphere.planet_symbol,
                    sphere.planet,
                    side_label(&sphere.side)
                )),
                tc_teal,
                false,
            ),
            add_style(Cell::new(&sphere.key_line), tc_gold, true),
            add_style(Cell::new(&sphere.line_name), tc_beige, false),
        ]);
    }
    writeln!(out, "{}", spheres_table).unwrap();

    // ── Thirteen steps ─────────────────────────────────────────────────
    let mut steps_table = Table::new();
    steps_table
        .load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_width(output_width())
        .set_header(vec![
            add_style(
                Cell::new(rust_i18n::t!("cli.label.step").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.name").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.key").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.shadow").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.gift").as_ref()),
                tc_coral,
                true,
            ),
            add_style(
                Cell::new(rust_i18n::t!("cli.label.siddhi").as_ref()),
                tc_coral,
                true,
            ),
        ]);

    for step in &venus.steps {
        let key_label = step_key_label(step, venus);
        let shadow = step
            .keys
            .iter()
            .filter_map(|key| key.shadow.as_deref())
            .collect::<Vec<_>>()
            .join(" · ");
        let gift = step
            .keys
            .iter()
            .filter_map(|key| key.gift.as_deref())
            .collect::<Vec<_>>()
            .join(" · ");
        let siddhi = step
            .keys
            .iter()
            .filter_map(|key| key.siddhi.as_deref())
            .collect::<Vec<_>>()
            .join(" · ");

        steps_table.add_row(vec![
            add_style(Cell::new(step.n.to_string()), tc_gold, true),
            add_style(Cell::new(&step.title), tc_gold, true),
            add_style(Cell::new(&key_label), tc_teal, false),
            add_style(Cell::new(&shadow), tc_beige, false),
            add_style(Cell::new(&gift), tc_beige, false),
            add_style(Cell::new(&siddhi), tc_beige, false),
        ]);
    }
    writeln!(out, "{}", steps_table).unwrap();

    if detail != DetailLevel::Detailed {
        return;
    }

    // ── Step-by-step reading ───────────────────────────────────────────
    let gold = colored::Color::TrueColor {
        r: 255,
        g: 215,
        b: 0,
    };
    let coral = colored::Color::TrueColor {
        r: 255,
        g: 160,
        b: 122,
    };
    let teal = colored::Color::TrueColor {
        r: 95,
        g: 158,
        b: 160,
    };
    let beige = colored::Color::TrueColor {
        r: 230,
        g: 228,
        b: 208,
    };

    for step in &venus.steps {
        let sphere = step
            .sphere
            .as_ref()
            .and_then(|key| venus.spheres.iter().find(|s| &s.key == key));

        let key_label = step_key_label(step, venus);
        writeln!(
            out,
            "\n  {}",
            format!(
                "{} {} · {} · {}",
                rust_i18n::t!("cli.label.step"),
                step.n,
                step.title,
                key_label
            )
            .color(gold)
            .bold()
        )
        .unwrap();

        if let Some(sphere) = sphere {
            writeln!(
                out,
                "    {} {}",
                format!("{}:", rust_i18n::t!("cli.label.question")).color(coral),
                sphere.question
            )
            .unwrap();
            writeln!(
                out,
                "    {} {}",
                format!("{}:", rust_i18n::t!("cli.label.moment")).color(coral),
                sphere.moment
            )
            .unwrap();
            if !sphere.description.is_empty() {
                write_wrapped(out, &sphere.description, 4, Some(beige), false);
            }
            writeln!(
                out,
                "    {}",
                format!(
                    "{} {}: {}",
                    rust_i18n::t!("cli.label.line"),
                    sphere.line,
                    sphere.line_name
                )
                .color(teal)
                .bold()
            )
            .unwrap();
            if !sphere.line_description.is_empty() {
                write_wrapped(out, &sphere.line_description, 6, Some(beige), false);
            }
        } else if !step.description.is_empty() {
            write_wrapped(out, &step.description, 4, Some(beige), false);
        }
    }

    if let Some(ref practice) = venus.practice {
        writeln!(
            out,
            "\n  {}",
            format!(
                "{}: {}",
                rust_i18n::t!("cli.label.practice"),
                practice.phases
            )
            .color(gold)
            .bold()
        )
        .unwrap();
        if !practice.phases_description.is_empty() {
            write_wrapped(out, &practice.phases_description, 4, Some(beige), false);
        }
        if !practice.description.is_empty() {
            write_wrapped(out, &practice.description, 4, Some(beige), false);
        }
    }
}

/// Key column for a Venus step: "⊕ 48.6" for spheres, "6 + 63" for passages.
fn step_key_label(step: &crate::models::VenusStep, venus: &crate::models::VenusSequence) -> String {
    if let Some(sphere) = step
        .sphere
        .as_ref()
        .and_then(|key| venus.spheres.iter().find(|s| &s.key == key))
    {
        let key = format!("{} {}", sphere.planet_symbol, sphere.key_line);
        match sphere.gate_name.as_deref() {
            Some(name) if !name.is_empty() => format!("{} {}", key, name),
            _ => key,
        }
    } else {
        step.gates
            .iter()
            .map(|gate| gate.to_string())
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

fn write_circuit_scores_table(
    out: &mut String,
    scores: &[crate::models::CircuitScoreItem],
    plain: bool,
    show_descriptions: bool,
) {
    use crate::circuit_score::group_by_circuit;

    writeln!(
        out,
        "\n{}",
        rust_i18n::t!("cli.section.circuits")
            .truecolor(95, 158, 160)
            .bold()
    )
    .unwrap();
    writeln!(out).unwrap();

    let add_style = |cell: Cell, color: TableColor, bold: bool| -> Cell {
        if plain {
            cell
        } else {
            let mut c = cell.fg(color);
            if bold {
                c = c.add_attribute(Attribute::Bold);
            }
            c
        }
    };

    let tc_coral = TableColor::Rgb {
        r: 255,
        g: 160,
        b: 122,
    };
    let tc_gold = TableColor::Rgb {
        r: 255,
        g: 215,
        b: 0,
    };
    let tc_teal = TableColor::Rgb {
        r: 95,
        g: 158,
        b: 160,
    };
    let tc_beige = TableColor::Rgb {
        r: 230,
        g: 228,
        b: 208,
    };
    let tc_grey = TableColor::DarkGrey;

    let mut headers = vec![
        add_style(
            Cell::new(rust_i18n::t!("cli.label.circuit").as_ref()),
            tc_coral,
            true,
        ),
        add_style(
            Cell::new(rust_i18n::t!("cli.label.score").as_ref()),
            tc_coral,
            true,
        ),
        add_style(
            Cell::new(rust_i18n::t!("cli.label.planets").as_ref()),
            tc_coral,
            true,
        ),
        add_style(
            Cell::new(rust_i18n::t!("cli.label.channels").as_ref()),
            tc_coral,
            true,
        ),
    ];
    if show_descriptions {
        headers.push(add_style(
            Cell::new(rust_i18n::t!("cli.label.description").as_ref()),
            tc_coral,
            true,
        ));
    }

    let mut table = Table::new();
    table
        .load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_width(output_width())
        .set_header(headers);

    let grouped = group_by_circuit(scores);

    for (_, circuit_name, circuit_desc, circuit_total, sub_items) in &grouped {
        let mut row = vec![
            add_style(Cell::new(format!("▶ {}", circuit_name)), tc_gold, true),
            add_style(Cell::new(format!("{:.1}", circuit_total)), tc_gold, true),
            add_style(Cell::new(""), tc_grey, false),
            add_style(Cell::new(""), tc_grey, false),
        ];
        if show_descriptions {
            let desc = if circuit_desc.is_empty() {
                "—".to_string()
            } else {
                circuit_desc.clone()
            };
            row.push(add_style(Cell::new(&desc), tc_beige, false));
        }
        table.add_row(row);

        // ── Sub-circuit rows ────────────────────────────────────────────
        for item in sub_items {
            let sub_label = format!("  └ {}", item.sub_circuit_name);
            let mut row = vec![
                add_style(Cell::new(&sub_label), tc_teal, false),
                add_style(Cell::new(format!("{:.1}", item.score)), tc_teal, true),
                add_style(
                    Cell::new(format!("{}p", item.planet_count)),
                    tc_beige,
                    false,
                ),
                add_style(
                    Cell::new(format!("{}ch", item.channel_count)),
                    tc_beige,
                    false,
                ),
            ];
            if show_descriptions {
                let desc = if item.description.is_empty() {
                    "—".to_string()
                } else {
                    item.description.clone()
                };
                row.push(add_style(Cell::new(&desc), tc_beige, false));
            }
            table.add_row(row);
        }
    }

    writeln!(out, "{}", table).unwrap();
}
