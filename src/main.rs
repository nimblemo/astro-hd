use astro_hd::calc;
use astro_hd::cli::{
    self, AnswerFormat, Cli, Commands, KbAction, ModelsAction, OutputFormat, TopicAction,
};
use astro_hd::config::Config;
use astro_hd::library;
use astro_hd::scenario::{
    builtin_topic_description_key, ContentNeeds, DetailLevel, RenderOptions, Scenario,
    ScenarioSet,
};
use clap::Parser;
use std::path::Path;

// Init translations
rust_i18n::i18n!("locales");

fn main() {
    let args = Cli::parse();

    // 1. Load configuration
    let mut config = Config::load();

    // Resolve language early so config listing and data are localized.
    let lang = args.lang.clone().unwrap_or_else(|| config.language.clone());
    rust_i18n::set_locale(&lang);

    // The background runtime is a hidden self-invocation: handle it first and
    // never extend its own lease.
    #[cfg(feature = "rag")]
    if let Some(Commands::Runtime { keep_alive }) = &args.command {
        let keep_alive = *keep_alive;
        if let Err(error) = astro_hd::runtime::run_daemon(keep_alive) {
            eprintln!("Error: {:#}", error);
            std::process::exit(1);
        }
        return;
    }

    // Any call keeps a running runtime (and its llama.cpp server) alive.
    #[cfg(feature = "rag")]
    astro_hd::runtime::touch(&config);

    // 2. Handle subcommands
    if let Some(command) = args.command.clone() {
        match command {
            Commands::Config {
                set_lang,
                set_scenarios,
                set_detail,
                set_topic,
                set_device,
                set_ocr_key,
                list_scenarios,
            } => {
                handle_config_command(
                    &mut config,
                    set_lang,
                    set_scenarios,
                    set_detail,
                    set_topic,
                    set_device,
                    set_ocr_key,
                    list_scenarios,
                );
                return; // Exit after handling config
            }
            Commands::Topics { action } => {
                match action {
                    // `topics` without a subcommand lists them as well.
                    None | Some(TopicAction::List) => print_topics(&config),
                }
                return;
            }
            Commands::Ask {
                question,
                query_scenario,
                index,
                force,
                top_k,
                answer_format,
            } => {
                handle_ask(
                    &args,
                    &config,
                    &lang,
                    question,
                    query_scenario,
                    index,
                    force,
                    top_k,
                    answer_format,
                );
                return;
            }
            Commands::Kb { action } => {
                handle_kb(&config, action);
                return;
            }
            Commands::Models { action } => {
                match action {
                    // `models` without a subcommand installs as well.
                    None | Some(ModelsAction::Install) => handle_models_install(&config),
                    Some(ModelsAction::Status) => handle_models_status(&config),
                    Some(ModelsAction::Stop) => handle_models_stop(&config),
                    Some(ModelsAction::Remove) => handle_models_remove(&config),
                }
                return;
            }
            // Handled before the match.
            #[cfg(feature = "rag")]
            Commands::Runtime { .. } => return,
        }
    }

    // 3. Resolve output scenarios and detail level
    // Priority: CLI flags > topic > config file > built-in defaults
    let render_options = resolve_render_options(&args, &config);

    // JSON/YAML always contain the full chart; scenarios affect only the table.
    let needs = if args.format == OutputFormat::Table {
        ContentNeeds::for_output(&render_options.scenarios, render_options.detail)
    } else {
        ContentNeeds::full()
    };

    // 4. Validate required arguments for calculation
    // Since we made them Option to support subcommands, we must check them here.
    if args.date.is_none() || args.time.is_none() || args.utc.is_none() {
        // If not running a subcommand and missing args, print help
        use clap::CommandFactory;
        let mut cmd = Cli::command();
        cmd.print_help().unwrap();
        std::process::exit(1);
    }

    let birth = match parse_birth_args(&args) {
        Ok(birth) => birth,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    // Calculate chart
    // We pass the resolved `lang` to calc::build_chart so it can pick the right DB
    // Note: rust_i18n::set_locale affects translations (t! macro),
    // but the database content is retrieved via getting the right DB instance.
    let chart = calc::build_chart(
        birth.year,
        birth.month,
        birth.day,
        birth.hour,
        birth.minute,
        birth.utc_offset,
        needs,
        &lang,
    );

    // 1. Console output (with colors)
    let output = cli::generate_output(&chart, &args.format, false, &render_options);
    if args.format == OutputFormat::Table && !args.no_pager {
        if let Err(e) = astro_hd::pager::page(&output) {
            eprintln!("Pager error: {}", e);
        }
    } else {
        println!("{}", output);
    }

    // 2. Save to file (if flag is specified)
    if let Some(ref save_val) = args.save {
        // Generate again without colors (plain=true)
        let file_output = cli::generate_output(&chart, &args.format, true, &render_options);

        let filename = if save_val == "default" {
            format!(
                "hd_chart_{}_{}.txt",
                birth.date_text,
                birth.time_text.replace(':', "-")
            )
        } else {
            save_val.clone()
        };

        match std::fs::write(&filename, file_output) {
            Ok(_) => println!(
                "\n{}",
                rust_i18n::t!("error.save_file", filename = filename)
            ),
            Err(e) => eprintln!(
                "\n{}",
                rust_i18n::t!("error.save_error", error = e.to_string())
            ),
        }
    }
}

struct Birth {
    year: i32,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    utc_offset: f64,
    date_text: String,
    time_text: String,
}

fn parse_birth_args(args: &Cli) -> Result<Birth, String> {
    let date_text = args
        .date
        .clone()
        .ok_or_else(|| "--date is required (YYYY-MM-DD)".to_string())?;
    let time_text = args
        .time
        .clone()
        .ok_or_else(|| "--time is required (HH:MM)".to_string())?;
    let utc_text = args
        .utc
        .clone()
        .ok_or_else(|| "--utc is required (e.g. +3)".to_string())?;

    let (year, month, day) = cli::parse_date(&date_text)?;
    let (hour, minute) = cli::parse_time(&time_text)?;
    let utc_offset = cli::parse_utc_offset(&utc_text)?;

    Ok(Birth {
        year,
        month,
        day,
        hour,
        minute,
        utc_offset,
        date_text,
        time_text,
    })
}

fn resolve_render_options(args: &Cli, config: &Config) -> RenderOptions {
    let cli_scenarios = args.scenarios.clone().map(ScenarioSet::new);
    let cli_topic = match args.topic.as_deref() {
        Some(name) => match config.resolve_topic(name) {
            Ok(parts) => Some(parts),
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        },
        None => None,
    };

    let (scenarios, fallback_detail) = if let Some(set) = cli_scenarios {
        (set, None)
    } else if let Some((detail, set)) = cli_topic {
        (set, Some(detail))
    } else {
        (config.output.scenario_set(), Some(config.output.detail))
    };

    let detail = args.detail.or(fallback_detail).unwrap_or_default();

    RenderOptions { scenarios, detail }
}

#[allow(clippy::too_many_arguments)]
#[cfg(feature = "rag")]
fn handle_ask(
    args: &Cli,
    config: &Config,
    lang: &str,
    question: Option<String>,
    query_scenario: String,
    index: bool,
    force: bool,
    top_k: Option<usize>,
    answer_format: AnswerFormat,
) {
    use astro_hd::rag::{self, AskOptions, BirthInput, SourceRef};

    if index {
        match rag::index(config, force) {
            Ok(report) => print_index_report(report),
            Err(e) => {
                eprintln!("Error: {:#}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    let birth = match parse_birth_args(args) {
        Ok(birth) => birth,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    // Explicit CLI scenario selection overrides the query scenario chart composition.
    let chart = if args.scenarios.is_some() || args.topic.is_some() || args.detail.is_some() {
        Some(resolve_render_options(args, config))
    } else {
        None
    };

    let options = AskOptions {
        birth: BirthInput {
            year: birth.year,
            month: birth.month,
            day: birth.day,
            hour: birth.hour,
            minute: birth.minute,
            utc_offset: birth.utc_offset,
        },
        question,
        query_scenario,
        chart,
        top_k,
        lang: lang.to_string(),
    };

    match rag::ask(config, options) {
        Ok(answer) => match answer_format {
            AnswerFormat::Text => {
                println!("{}", answer.answer);
                if !answer.sources.is_empty() {
                    println!("\n{}", rust_i18n::t!("query.sources"));
                    for source in &answer.sources {
                        println!("  - {} ({:.3})", source.source, source.score);
                    }
                }
            }
            AnswerFormat::Json => {
                #[derive(serde::Serialize)]
                struct AskJson<'a> {
                    scenario: &'a str,
                    question: &'a str,
                    answer: &'a str,
                    sources: &'a [SourceRef],
                }

                let payload = AskJson {
                    scenario: &answer.scenario,
                    question: &answer.question,
                    answer: &answer.answer,
                    sources: &answer.sources,
                };
                match serde_json::to_string_pretty(&payload) {
                    Ok(json) => println!("{}", json),
                    Err(e) => {
                        eprintln!("Error: {}", e);
                        std::process::exit(1);
                    }
                }
            }
        },
        Err(e) => {
            eprintln!("Error: {:#}", e);
            std::process::exit(1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[cfg(not(feature = "rag"))]
fn handle_ask(
    _args: &Cli,
    _config: &Config,
    _lang: &str,
    _question: Option<String>,
    _query_scenario: String,
    _index: bool,
    _force: bool,
    _top_k: Option<usize>,
    _answer_format: AnswerFormat,
) {
    eprintln!("{}", rust_i18n::t!("query.rag_disabled"));
    std::process::exit(1);
}

#[cfg(feature = "rag")]
fn print_index_report(report: astro_hd::rag::IndexReport) {
    let key = if report.reused {
        "query.index_ready"
    } else {
        "query.indexed"
    };
    println!(
        "{}",
        rust_i18n::t!(key, files = report.files, chunks = report.chunks)
    );
}

fn handle_models_install(config: &Config) {
    #[cfg(feature = "rag")]
    if let Err(e) = astro_hd::rag::install(config) {
        eprintln!("Error: {:#}", e);
        std::process::exit(1);
    }
    #[cfg(not(feature = "rag"))]
    rag_disabled(config);
}

fn handle_models_status(config: &Config) {
    #[cfg(feature = "rag")]
    {
        println!(
            "{:<12}{:<28}{:<12}{:>10}  Path",
            "Component", "Details", "State", "Size"
        );
        for component in astro_hd::rag::components(config) {
            println!(
                "{:<12}{:<28}{:<12}{:>10}  {}",
                component.name,
                component.detail,
                if component.installed {
                    "installed"
                } else {
                    "missing"
                },
                if component.installed {
                    astro_hd::rag::human_size(component.bytes)
                } else {
                    "-".to_string()
                },
                component.path.display()
            );
        }

        println!();
        match astro_hd::runtime::status(config) {
            Some(status) => {
                println!(
                    "Runtime: running (pid {}, up {}s, idle timeout {}s, expires in {}s)",
                    status.pid,
                    status.uptime_secs,
                    status.keep_alive_secs,
                    status.expires_in_secs
                );
                match (status.llama_port, status.llama_backend) {
                    (Some(port), Some(backend)) => {
                        println!("  llama.cpp: 127.0.0.1:{port} ({backend})")
                    }
                    _ => println!("  llama.cpp: not started"),
                }
            }
            None => println!("Runtime: not running"),
        }
    }
    #[cfg(not(feature = "rag"))]
    rag_disabled(config);
}

fn handle_models_stop(config: &Config) {
    #[cfg(feature = "rag")]
    if astro_hd::runtime::stop(config) {
        println!("Runtime stopped.");
    } else {
        println!("Runtime is not running.");
    }
    #[cfg(not(feature = "rag"))]
    rag_disabled(config);
}

fn handle_models_remove(config: &Config) {
    #[cfg(feature = "rag")]
    {
        // The runtime holds a lock on the binaries; stop it before deleting.
        astro_hd::runtime::stop(config);
        match astro_hd::rag::remove(config) {
            Ok(0) => println!("Nothing to remove."),
            Ok(freed) => println!(
                "Removed RAG artifacts ({})",
                astro_hd::rag::human_size(freed)
            ),
            Err(e) => {
                eprintln!("Error: {:#}", e);
                std::process::exit(1);
            }
        }
    }
    #[cfg(not(feature = "rag"))]
    rag_disabled(config);
}

#[cfg(not(feature = "rag"))]
fn rag_disabled(config: &Config) {
    let _ = config;
    println!("{}", rust_i18n::t!("query.rag_disabled"));
}

fn handle_kb(config: &Config, action: KbAction) {
    match action {
        KbAction::Path => {
            println!("{}", library::data_dir(config).display());
            println!("  registry:  {}", library::registry_file(config).display());
            println!("  converted: {}", library::converted_dir(config).display());
        }

        KbAction::List => match library::list(config) {
            Ok(entries) => {
                if entries.is_empty() {
                    println!("Registry is empty. Use `astro-hd kb add <path>`.");
                    return;
                }
                for entry in &entries {
                    let state = match entry.state {
                        library::DocumentState::Ok => "ok",
                        library::DocumentState::Stale => "stale",
                        library::DocumentState::Missing => "missing",
                    };
                    println!(
                        "{}  {:<7} {:>9}  {}  {}",
                        entry.record.id,
                        state,
                        format_size(entry.record.size),
                        format_unix(entry.record.modified),
                        entry.record.path
                    );
                    if let Some(origin) = &entry.record.origin {
                        println!("               from {}", origin);
                    }
                }
                println!("\n{} document(s)", entries.len());
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        },

        KbAction::Add { path, force } => match library::add(config, Path::new(&path), force) {
            Ok(report) => {
                for document in &report.added {
                    println!("registered  {}", document.path);
                }
                for document in &report.updated {
                    println!("updated     {}", document.path);
                }
                #[cfg(feature = "rag")]
                match astro_hd::rag::index(config, false) {
                    Ok(index_report) => print_index_report(index_report),
                    Err(e) => {
                        eprintln!(
                            "Error: indexing failed, the documents are registered — {:#}",
                            e
                        );
                        std::process::exit(1);
                    }
                }
                #[cfg(not(feature = "rag"))]
                println!("{}", rust_i18n::t!("query.rag_disabled"));
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        },

        KbAction::Remove { name } => match library::remove(config, &name) {
            Ok(document) => println!("Removed {} ({})", document.path, document.id),
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        },

        KbAction::Verify => match library::verify(config) {
            Ok(entries) => {
                if entries.is_empty() {
                    println!("Registry is empty. Use `astro-hd kb add <path>`.");
                    return;
                }
                let mut problems = 0;
                for entry in &entries {
                    match &entry.problem {
                        None => println!("ok       {} ({})", entry.record.path, entry.record.id),
                        Some(problem) => {
                            problems += 1;
                            println!(
                                "problem  {} ({}) — {}",
                                entry.record.path, entry.record.id, problem
                            );
                        }
                    }
                }
                if problems > 0 {
                    eprintln!("\n{} document(s) need attention", problems);
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        },

        KbAction::Reindex { force } => {
            #[cfg(feature = "rag")]
            {
                match astro_hd::rag::index(config, force) {
                    Ok(report) => print_index_report(report),
                    Err(e) => {
                        eprintln!("Error: {:#}", e);
                        std::process::exit(1);
                    }
                }
            }
            #[cfg(not(feature = "rag"))]
            {
                let _ = force;
                eprintln!("{}", rust_i18n::t!("query.rag_disabled"));
                std::process::exit(1);
            }
        }

        KbAction::Search { query, top_k } => {
            #[cfg(feature = "rag")]
            {
                match astro_hd::rag::search(config, &query, top_k) {
                    Ok(hits) => {
                        if hits.is_empty() {
                            println!("No matches.");
                        }
                        for hit in hits {
                            let snippet: String = hit.text.chars().take(240).collect();
                            println!("{:.3}  {}", hit.score, hit.source);
                            println!("    {}", snippet.replace('\n', " "));
                        }
                    }
                    Err(e) => {
                        eprintln!("Error: {:#}", e);
                        std::process::exit(1);
                    }
                }
            }
            #[cfg(not(feature = "rag"))]
            {
                let _ = (query, top_k);
                eprintln!("{}", rust_i18n::t!("query.rag_disabled"));
                std::process::exit(1);
            }
        }
    }
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{:.1} MB", bytes as f64 / (KB * KB))
    }
}

fn format_unix(secs: u64) -> String {
    chrono::DateTime::from_timestamp(secs as i64, 0)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "-".to_string())
}

#[allow(clippy::too_many_arguments)]
fn handle_config_command(
    config: &mut Config,
    set_lang: Option<String>,
    set_scenarios: Option<Vec<Scenario>>,
    set_detail: Option<DetailLevel>,
    set_topic: Option<String>,
    set_device: Option<String>,
    set_ocr_key: Option<String>,
    list_scenarios: bool,
) {
    if list_scenarios {
        print_scenarios(config);
        return;
    }

    let mut changed = false;

    if let Some(lang) = set_lang {
        match config.set_language(&lang) {
            Ok(_) => {
                rust_i18n::set_locale(&config.language);
                println!("Default language set to '{}'", lang);
                changed = true;
            }
            Err(e) => eprintln!("Error: {}", e),
        }
    }

    if let Some(scenarios) = set_scenarios {
        match config.set_scenarios(scenarios) {
            Ok(_) => {
                println!(
                    "Default scenarios set to: {}",
                    format_scenarios(&config.output.scenario_set())
                );
                changed = true;
            }
            Err(e) => eprintln!("Error: {}", e),
        }
    }

    if let Some(detail) = set_detail {
        match config.set_detail(detail) {
            Ok(_) => {
                println!("Default detail set to '{}'", detail);
                changed = true;
            }
            Err(e) => eprintln!("Error: {}", e),
        }
    }

    if let Some(name) = set_topic {
        match config.set_topic(&name) {
            Ok(_) => {
                println!(
                    "Default output set from topic '{}': detail={}, scenarios={}",
                    name,
                    config.output.detail,
                    format_scenarios(&config.output.scenario_set())
                );
                changed = true;
            }
            Err(e) => eprintln!("Error: {}", e),
        }
    }

    if let Some(device) = set_device {
        match config.set_device(&device) {
            Ok(_) => {
                println!("Inference device set to '{}'", config.rag.device);
                changed = true;
            }
            Err(e) => eprintln!("Error: {}", e),
        }
    }

    if let Some(key) = set_ocr_key {
        match config.set_ocr_api_key(&key) {
            Ok(_) => {
                println!("Firecrawl API key set ({})", mask_secret(key.trim()));
                changed = true;
            }
            Err(e) => eprintln!("Error: {}", e),
        }
    }

    if !changed {
        println!("Default language: {}", config.language);
        println!("Default detail: {}", config.output.detail);
        println!(
            "Default scenarios: {}",
            format_scenarios(&config.output.scenario_set())
        );
        #[cfg(feature = "rag")]
        {
            let resolved = astro_hd::llama::resolve(&config.rag)
                .map(|backend| backend.label().to_string())
                .unwrap_or_else(|_| "none detected".to_string());
            println!("Inference device: {} ({})", config.rag.device, resolved);
        }
        match config.rag.ocr.api_key.as_deref() {
            Some(key) => println!("Firecrawl API key: set ({})", mask_secret(key)),
            None => println!(
                "Firecrawl API key: not set (env: {})",
                config.rag.ocr.api_key_env
            ),
        }
    }
}

/// Show only the last four characters of a secret.
fn mask_secret(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 4 {
        return "****".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("…{}", tail)
}

fn print_scenarios(config: &Config) {
    let active = config.output.scenario_set();

    println!("Available scenarios (render order):");
    for scenario in Scenario::ALL {
        let marker = if active.contains(scenario) { "*" } else { " " };
        println!(
            "  {} {:<13} {}",
            marker,
            scenario.id(),
            rust_i18n::t!(scenario.title_key())
        );
    }

    println!();
    print_topics(config);

    println!(
        "\nCurrent defaults: detail={}, scenarios={}",
        config.output.detail,
        format_scenarios(&active)
    );
    println!("(* — scenarios enabled by default)");
}

fn print_topics(config: &Config) {
    println!("Available topics:");
    for name in config.available_topics() {
        let (detail, set) = match config.resolve_topic(&name) {
            Ok(parts) => parts,
            Err(_) => continue,
        };

        let description = if config.topics.contains_key(&name) {
            rust_i18n::t!("topic.custom").to_string()
        } else {
            builtin_topic_description_key(&name)
                .map(|key| rust_i18n::t!(key).to_string())
                .unwrap_or_default()
        };

        println!("  {:<14} {}", name, description);
        println!("  {:<14} {} · {}", "", detail, format_scenarios(&set));
    }
}

fn format_scenarios(set: &ScenarioSet) -> String {
    if set.is_empty() {
        "none".to_string()
    } else {
        set.ids().join(",")
    }
}
