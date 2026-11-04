use astro_hd::calc;
use astro_hd::cli::{self, Cli, Commands, OutputFormat, PresetAction};
use astro_hd::config::Config;
use astro_hd::scenario::{
    builtin_preset, builtin_preset_description_key, ContentNeeds, DetailLevel, RenderOptions,
    Scenario, ScenarioSet,
};
use clap::Parser;

// Init translations
rust_i18n::i18n!("locales");

fn main() {
    let args = Cli::parse();

    // 1. Load configuration
    let mut config = Config::load();

    // Resolve language early so config listing and data are localized.
    let lang = args.lang.clone().unwrap_or_else(|| config.language.clone());
    rust_i18n::set_locale(&lang);

    // 2. Handle subcommands
    if let Some(command) = args.command {
        match command {
            Commands::Config {
                set_lang,
                set_scenarios,
                set_detail,
                set_preset,
                list_scenarios,
            } => {
                handle_config_command(
                    &mut config,
                    set_lang,
                    set_scenarios,
                    set_detail,
                    set_preset,
                    list_scenarios,
                );
                return; // Exit after handling config
            }
            Commands::Presets { action } => {
                match action {
                    // `presets` without a subcommand lists them as well.
                    None | Some(PresetAction::List) => print_presets(&config),
                }
                return;
            }
        }
    }

    // 3. Resolve output scenarios and detail level
    // Priority: CLI flags > preset > config file > built-in defaults
    let cli_scenarios = args.scenarios.map(ScenarioSet::new);
    let cli_preset = match args.preset.as_deref() {
        Some(name) => match config.resolve_preset(name) {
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
    } else if let Some((detail, set)) = cli_preset {
        (set, Some(detail))
    } else if args.short {
        // --short is an alias for --preset short
        let (detail, set) = builtin_preset("short").expect("short preset is built-in");
        (set, Some(detail))
    } else {
        (config.output.scenario_set(), Some(config.output.detail))
    };

    let detail = args
        .detail
        .or(if args.short {
            Some(DetailLevel::Compact)
        } else {
            None
        })
        .or(fallback_detail)
        .unwrap_or_default();

    let render_options = RenderOptions { scenarios, detail };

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

    let date_str = args.date.unwrap();
    let time_str = args.time.unwrap();
    let utc_str = args.utc.unwrap();

    // Parse input data
    let (year, month, day) = match cli::parse_date(&date_str) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    let (hour, min) = match cli::parse_time(&time_str) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    let utc_offset = match cli::parse_utc_offset(&utc_str) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    // Calculate chart
    // We pass the resolved `lang` to calc::build_chart so it can pick the right DB
    // Note: rust_i18n::set_locale affects translations (t! macro),
    // but the database content is retrieved via getting the right DB instance.
    let lang = args.lang.unwrap_or(config.language);
    let chart = calc::build_chart(year, month, day, hour, min, utc_offset, needs, &lang);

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
            format!("hd_chart_{}_{}.txt", date_str, time_str.replace(':', "-"))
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

fn handle_config_command(
    config: &mut Config,
    set_lang: Option<String>,
    set_scenarios: Option<Vec<Scenario>>,
    set_detail: Option<DetailLevel>,
    set_preset: Option<String>,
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

    if let Some(name) = set_preset {
        match config.set_preset(&name) {
            Ok(_) => {
                println!(
                    "Default output set from preset '{}': detail={}, scenarios={}",
                    name,
                    config.output.detail,
                    format_scenarios(&config.output.scenario_set())
                );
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
    }
}

fn print_scenarios(config: &Config) {
    let active = config.output.scenario_set();

    println!("Available scenarios (render order):");
    for scenario in Scenario::ALL {
        let marker = if active.contains(scenario) { "*" } else { " " };
        println!(
            "  {} {:<11} {}",
            marker,
            scenario.id(),
            rust_i18n::t!(scenario.title_key())
        );
    }

    println!();
    print_presets(config);

    println!(
        "\nCurrent defaults: detail={}, scenarios={}",
        config.output.detail,
        format_scenarios(&active)
    );
    println!("(* — scenarios enabled by default)");
}

fn print_presets(config: &Config) {
    println!("Available presets:");
    for name in config.available_presets() {
        let (detail, set) = match config.resolve_preset(&name) {
            Ok(parts) => parts,
            Err(_) => continue,
        };

        let description = if config.presets.contains_key(&name) {
            rust_i18n::t!("preset.custom").to_string()
        } else {
            builtin_preset_description_key(&name)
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
