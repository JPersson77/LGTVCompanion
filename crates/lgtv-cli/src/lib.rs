//! lgtvcli: command-line tool for LG webOS TVs, compatible with `LGTVcli.exe`
//! (`Docs/Commandline.md`).
//!
//! The whole CLI lives in this library; the two programs `lgtvcli` and `lgtvcliw`
//! (`src/programs/`, not Rust's usual `src/bin/`, which the repo's .gitignore
//! excludes) only call [`main`]. Like one static library linked into two .exe
//! projects that differ only in /SUBSYSTEM (plan.md decision M9).

mod executor;
mod neighbour;
mod output;
mod restart;
mod wizard;

use executor::{DirectExecutor, Executor};
use lgtv_core::command::{Command, is_setup_name, parse_command, split_command_line};
use lgtv_core::config::Config;
use lgtv_core::{help, paths};
use output::Output;
use serde_json::json;
use std::io::Write;

// PORT-NOTE: the C++ CLI always exits with 0, also on errors. Kept, except for the new
// `-setup` (exit code 1 when nothing was saved; plan.md decision 2026-12-11).
// PORT-NOTE: C++ calls SetThreadExecutionState(ES_AWAYMODE_REQUIRED | ES_CONTINUOUS)
// while running (Windows only). Not ported: it only matters on PCs with away mode
// enabled, which is off by default (plan.md decision M9).
//
// `#[tokio::main]` starts one async runtime for the whole run and runs this function on
// it, like creating a boost::asio io_context and calling run() on the main thread. It
// works on any function, not just the program's `main`; callers see a plain `fn main()`.
// "current_thread": everything runs on this one thread; tasks take turns at `.await`.
/// The CLI's entry point: reads the process arguments, runs them, exits the process.
#[tokio::main(flavor = "current_thread")]
pub async fn main() {
    // `args_os` + lossy conversion: never panics on non-UTF-8 arguments.
    let args: Vec<String> = std::env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let mut stdout = std::io::stdout().lock();
    let code = run(&args, &mut stdout).await;
    drop(stdout);
    // `exit` instead of returning: after Ctrl+C in `-setup` a read of the console may
    // still be waiting, and returning would wait for it while the runtime shuts down.
    std::process::exit(code);
}

/// Write `text` and flush, so each result appears as soon as it is ready.
/// Errors (e.g. a closed pipe) are ignored, like C++ std::cout.
fn print(out: &mut impl Write, text: &str) {
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

/// Run one command line; returns the exit code.
async fn run(args: &[String], out: &mut impl Write) -> i32 {
    if let Some(code) = run_setup_line(args, out).await {
        return code;
    }
    run_commands(args, out).await;
    0
}

/// `-setup`, which must be alone on the line (plan.md decision 2026-12-11). None if
/// the line has no `-setup`.
async fn run_setup_line(args: &[String], out: &mut impl Write) -> Option<i32> {
    let args = args.get(1..).unwrap_or_default();
    if !args.first().is_some_and(|first| first.starts_with('-')) {
        return None;
    }
    let commands = split_command_line(args);
    let has_setup = commands.iter().any(
        |words| matches!(parse_command(words), Ok(parsed) if parsed.command == Command::Setup),
    );
    if !has_setup {
        return None;
    }
    if commands.len() > 1 {
        print(out, "-setup must be used on its own.\n");
        return Some(1);
    }
    Some(run_setup(out).await)
}

/// The setup wizard on the console. Exit code 0 if a TV was saved, else 1.
async fn run_setup(out: &mut impl Write) -> i32 {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() {
        print(
            out,
            "-setup is interactive: run it in a terminal, or use -scan, -add_device and -pair.\n",
        );
        return 1;
    }
    let config_path = paths::config_file();
    let mut input = tokio::io::BufReader::new(tokio::io::stdin());
    let mut progress = wizard::Progress::default();
    // Ctrl+C: a future that finishes when it is pressed (or never, if the handler
    // can't be installed).
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    // `select!` runs both and keeps whichever finishes first; the other is dropped
    // (cancelled at its current `.await`, so never in the middle of a config write).
    let finished = tokio::select! {
        result = wizard::run(&wizard::Network, &config_path, &mut input, out, &mut progress) => {
            result.is_ok()
        }
        _ = ctrl_c => false,
    };
    if !finished {
        print(out, "\nSetup cancelled.\n");
        if !progress.saved.is_empty() && cfg!(windows) {
            print(out, "Run lgtvcli -restart to apply the saved changes.\n");
        }
    }
    if progress.saved.is_empty() { 1 } else { 0 }
}

/// Port of: LGTV Companion Console/Console.cpp main()
async fn run_commands(args: &[String], out: &mut impl Write) {
    let program = args.first().map(String::as_str).unwrap_or("lgtvcli");
    let args = args.get(1..).unwrap_or_default();

    // No arguments: usage text (not JSON)
    if args.is_empty() {
        return print(out, &help::usage_text(program));
    }
    // The first argument must be a command
    if !args[0].starts_with('-') {
        return print_error(
            out,
            "Invalid command line format.Please prefix command with '-'.",
        );
    }
    let commands = split_command_line(args);

    let config_path = paths::config_file();
    let config = match Config::load(&config_path) {
        Ok(config) => config,
        Err(_) => return print_error(out, "Could not load the configuration file."),
    };
    if config.devices.is_empty() && !only_setup_commands(&commands) {
        // PORT-NOTE: wording kept verbatim for now, also on Linux (plan.md Q5).
        return print_error(
            out,
            "No devices configured. Please start LGTV Companion UI to configure your devices.",
        );
    }

    let mut executor = DirectExecutor::new(&config, &config_path);
    let mut output = Output::new();
    for words in &commands {
        let result = match parse_command(words) {
            Err(error) => error.to_json().to_string(),
            Ok(parsed) => match &parsed.command {
                Command::Output(format) => {
                    // Output settings print nothing
                    output.set_format(format);
                    continue;
                }
                Command::Help => help::help_text(),
                _ => executor.execute(&parsed).await,
            },
        };
        print(out, &output.render(&result));
    }
}

/// True if the line has at least one setup command (e.g. `-scan`) and otherwise only
/// output settings: such a line runs without configured devices. Anything else
/// keeps the C++ "No devices configured" error, including `-help`.
fn only_setup_commands(commands: &[Vec<String>]) -> bool {
    let mut has_setup = false;
    for words in commands {
        match parse_command(words) {
            Ok(parsed) if parsed.command.is_setup() => has_setup = true,
            // A setup command with bad arguments: let it print its own error
            Err(error) if is_setup_name(&error.command) => has_setup = true,
            Ok(parsed) if matches!(parsed.command, Command::Output(_)) => {}
            _ => return false,
        }
    }
    has_setup
}

fn print_error(out: &mut impl Write, message: &str) {
    print(out, &format!("{}\n", json!({ "error": message })));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(args: &[&str]) -> Vec<Vec<String>> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        split_command_line(&args)
    }

    #[test]
    fn setup_lines_run_without_devices() {
        assert!(only_setup_commands(&line(&["-scan"])));
        assert!(only_setup_commands(&line(&["-of", "-scan"])));
        assert!(!only_setup_commands(&line(&["-of"])));
        assert!(!only_setup_commands(&line(&["-help"])));
        assert!(!only_setup_commands(&line(&["-scan", "-help"])));
        assert!(!only_setup_commands(&line(&["-scan", "-poweron"])));
        assert!(!only_setup_commands(&line(&["-scan", "-nonsense"])));
        assert!(only_setup_commands(&line(&["-add_device", "1.2.3"])));
    }
}
