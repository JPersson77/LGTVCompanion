//! Help and usage texts for the command-line tool.

use crate::APP_VERSION;
use crate::lg_api::raw_string_literal;

// A copy of Common/help_commands.h with the Rust-only commands added (plan.md decision
// 2026-12-11, Q9). Re-sync by hand when master changes the C++ file.
const HELP_H: &str = include_str!("help_commands.h");

/// The `-help` text: the C++ help (`Common/help_commands.h`) plus the Rust-only
/// setup commands.
///
/// Port of: LGTV Companion Console/Console.cpp helpText()
pub fn help_text() -> String {
    raw_string_literal(HELP_H).replace("%%VER%%", &format!("v {APP_VERSION}"))
}

/// Text printed when the tool is started without arguments (ends with a newline).
///
/// Port of: LGTV Companion Console/Console.cpp main() (argc == 1)
pub fn usage_text(program: &str) -> String {
    format!(
        "LGTV Companion CLI v{APP_VERSION}\n\n\
         Usage is {program} [-command] [[Argument 1] ... [Argument X]] [[Device1|Name]...[DeviceX|Name]]\n\n\
         Use -help for an overview of commands, or for the full documentation please visit:\n\
         https://github.com/JPersson77/LGTVCompanion/blob/master/Docs/Commandline.md\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_lists_setup_commands() {
        let help = help_text();
        assert!(help.contains("\n## Device setup (lgtvcli only) ##\n-setup "));
        assert!(help.contains("\n-scan "));
        assert!(help.contains("\n-pair "));
        assert!(help.contains("\n-add_device [ip] [mac] [name] "));
        assert!(help.contains("\n-restart "));
        // The C++ text is still all there
        assert!(help.contains("\n-powerOn "));
        assert!(help.trim_end().ends_with("\"options\" category"));
    }

    #[test]
    fn help_text_has_version_and_no_crlf() {
        let help = help_text();
        assert!(help.starts_with("\n _ "));
        assert!(help.contains(&format!("Command Line Interface v {APP_VERSION}")));
        assert!(!help.contains("%%VER%%"));
        assert!(!help.contains('\r'));
    }

    #[test]
    fn usage_text_names_program() {
        let usage = usage_text("lgtvcli");
        assert!(usage.contains("Usage is lgtvcli [-command]"));
        assert!(usage.ends_with("Commandline.md\n"));
    }
}
