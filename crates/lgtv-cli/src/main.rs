//! lgtvcli: command-line tool for LG webOS TVs, compatible with `LGTVcli.exe`
//! (`Docs/Commandline.md`).

mod executor;
mod output;

use executor::{DirectExecutor, Executor};
use lgtv_core::command::{Command, parse_command, split_command_line};
use lgtv_core::config::Config;
use lgtv_core::{help, paths};
use output::Output;
use serde_json::json;
use std::io::Write;

// PORT-NOTE: the C++ CLI always exits with 0, also on errors. Kept.
// PORT-NOTE: C++ calls SetThreadExecutionState(ES_AWAYMODE_REQUIRED) while running
// (Windows only); not ported yet (Windows per-OS module, milestone M9).
//
// `#[tokio::main]` starts one async runtime for the whole run and runs `main` on it,
// like creating a boost::asio io_context and calling run() on the main thread.
// "current_thread": everything runs on this one thread; tasks take turns at `.await`.
#[tokio::main(flavor = "current_thread")]
async fn main() {
    // `args_os` + lossy conversion: never panics on non-UTF-8 arguments.
    let args: Vec<String> = std::env::args_os()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let mut stdout = std::io::stdout().lock();
    run(&args, &mut stdout).await;
}

/// Write `text` and flush, so each result appears as soon as it is ready.
/// Errors (e.g. a closed pipe) are ignored, like C++ std::cout.
fn print(out: &mut impl Write, text: &str) {
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

/// Port of: LGTV Companion Console/Console.cpp main()
async fn run(args: &[String], out: &mut impl Write) {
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
    if config.devices.is_empty() {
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

fn print_error(out: &mut impl Write, message: &str) {
    print(out, &format!("{}\n", json!({ "error": message })));
}
