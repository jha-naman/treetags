#![doc = include_str!("../README.md")]

use std::path::Path;
use std::process;

mod built_in_grammars;
mod builtin_langs;
mod config;
mod decode_to_utf8;
mod file_finder;
mod grammar_manager;
mod kinds_listing;
mod lang_resolve;
mod language_parser;
mod parser;
mod queries;
mod shell_to_regex;
mod split_by_newlines;
mod tag;
mod tag_processor;
mod tag_styles_listing;
mod tag_writer;
mod tags_config;
mod user_grammars;

use crate::config::Config;
use crate::file_finder::FileFinder;
use crate::tag_processor::TagProcessor;
use crate::tag_writer::TagWriter;
use rayon::slice::ParallelSliceMut;

use clap_complete::generate;

fn main() {
    let config = Config::new();

    if handle_early_exit_commands(&config) {
        return;
    }

    let tag_file_path = match file_finder::determine_tag_file_path(&config.tag_file, config.append)
    {
        Ok(path) => path,
        Err(err) => {
            eprintln!("{}", err);
            process::exit(1);
        }
    };

    let file_finder = match FileFinder::from_patterns(config.exclude.clone(), config.recurse) {
        Ok(finder) => finder,
        Err(err) => {
            eprintln!("{}", err);
            process::exit(1);
        }
    };

    let file_result = if !config.file_names.is_empty() {
        file_finder.get_files_from_paths(&config.file_names)
    } else {
        file_finder.get_files_from_paths(&[".".to_string()])
    };

    file_result.print_errors();

    if file_result.files.is_empty() && file_result.has_errors() {
        eprintln!("No files found due to errors");
        process::exit(1);
    }

    let files = file_result.files;

    if config.suggest_grammars {
        suggest_grammars(&config, &files);
        return;
    }

    let tag_processor = TagProcessor::new(tag_file_path.clone(), config.workers, config.clone());
    let mut tags = tag_processor.process_files(files);

    if config.append {
        let existing_tags = file_finder::parse_tag_file(&tag_file_path);
        tags.extend(existing_tags);
    }

    if config.sort {
        tags.par_sort_unstable_by(|a, b| a.sort_cmp(b));
    }

    let tag_writer = TagWriter::new(tag_file_path);
    tag_writer.write_tags(&mut tags, true, config.sort);
}

fn handle_early_exit_commands(config: &Config) -> bool {
    if let Some(language) = &config.list_tag_styles {
        if let Err(error) = tag_styles_listing::handle(language, config) {
            eprintln!("treetags: {error}");
            process::exit(1);
        }
        return true;
    }
    if let Some(command) = &config.command {
        match command {
            config::Commands::Completions { shell } => {
                let mut cmd = config.augmented_command_for_completions();
                let bin_name = cmd.get_name().to_string();
                generate(*shell, &mut cmd, bin_name, &mut std::io::stdout());
            }
            config::Commands::Grammar { action } => {
                if let Err(err) = grammar_manager::handle(action, config) {
                    eprintln!("error: {err:#}");
                    process::exit(1);
                }
            }
        }
        return true;
    }
    if let Some(lang) = &config.list_kinds {
        let lang_opt = if lang.is_empty() {
            None
        } else {
            Some(lang.as_str())
        };
        kinds_listing::handle(lang_opt, config);
        return true;
    }
    if config.print_language {
        print_languages(config);
        return true;
    }
    if let Some(lang) = &config.list_maps {
        list_maps(config, lang);
        return true;
    }
    if config.list_languages {
        list_languages(config);
        return true;
    }
    false
}

/// Prints the effective extension/pattern maps (optionally for one language).
fn list_maps(config: &Config, only: &str) {
    let registry = language_parser::LanguageParserRegistry::new(config);
    let filter = if only.is_empty() { None } else { Some(only) };
    for (lang, exts, patterns) in registry.language_maps() {
        if filter.is_some_and(|f| !lang.eq_ignore_ascii_case(f)) {
            continue;
        }
        let mut items: Vec<String> = exts.iter().map(|e| format!(".{e}")).collect();
        items.extend(patterns.iter().cloned());
        println!("{:<12} {}", lang, items.join(" "));
    }
}

/// Print every supported language, one per line, sorted by name.
/// Non-native languages are tagged `[wasm grammar]` or `[user provided grammar]`;
/// a source shadowed by a higher-priority one is tagged `[<kind>, overridden]`.
fn list_languages(config: &Config) {
    use language_parser::SourceKind;

    let registry = language_parser::LanguageParserRegistry::new(config);
    // Sort by name, then winners before overridden within the same name.
    let mut rows: Vec<(&str, bool, SourceKind)> = registry
        .language_sources()
        .iter()
        .map(|s| (s.name.as_str(), s.won, s.kind))
        .collect();
    rows.sort_by(|a, b| {
        a.0.to_lowercase()
            .cmp(&b.0.to_lowercase())
            .then(b.1.cmp(&a.1))
    });

    for (name, won, kind) in rows {
        let tag = match (won, kind) {
            (true, SourceKind::Native) => String::new(),
            (true, _) => format!("[{}]", kind.label()),
            (false, _) => format!("[{}, overridden]", kind.label()),
        };
        if tag.is_empty() {
            println!("{name}");
        } else {
            println!("{name:<18}{tag}");
        }
    }
}

/// Prints the resolved language (or `NONE`) for each supplied file and returns.
fn print_languages(config: &Config) {
    let registry = language_parser::LanguageParserRegistry::new(config);
    let cwd = std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf());
    for name in &config.file_names {
        let path = cwd.join(name);
        let lang = tag_processor::select_language(&registry, config, &path, Path::new(name))
            .map(|sel| registry.parser(sel.lang).language_name().to_string())
            .unwrap_or_else(|| "NONE".to_string());
        println!("{}: {}", name, lang);
    }
}

mod wasm_grammars;

/// Suggestions use language metadata and file presence, without compiling WASM.
fn suggest_grammars(config: &Config, files: &[String]) {
    let registry = language_parser::LanguageParserRegistry::new(config);
    let cwd = std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf());
    let mut missing = std::collections::BTreeSet::new();
    for file in files {
        let Some(selection) =
            tag_processor::select_language(&registry, config, &cwd.join(file), Path::new(file))
        else {
            continue;
        };
        if let Some(name) = registry.parser(selection.lang).wasm_grammar_name(&registry) {
            if let Some(grammar) = wasm_grammars::GRAMMARS.iter().find(|g| g.name == name) {
                let path = grammar.path(&config.wasm_grammars_dir);
                if !path.is_file() {
                    missing.insert((name.to_string(), path));
                }
            }
        }
    }
    if missing.is_empty() {
        println!("No missing WASM grammars for the selected files.");
    } else {
        println!("WASM grammars needed by the selected files:");
        for (name, path) in missing {
            println!(
                "{name}\t{}\ttreetags grammar install {name}",
                path.display()
            );
        }
    }
}
