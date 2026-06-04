//! Command-line argument parsing using clap.

use clap::Parser;
use std::io::IsTerminal;
use std::path::PathBuf;

/// `sel` — Select slices from text files by line numbers, ranges, positions, or regex.
#[derive(Parser, Debug)]
#[command(name = "sel")]
#[command(author = "InkyQuill")]
#[command(version = "0.1.0")]
#[command(about = "Select slices from text files", long_about = None)]
#[command(
    long_about = "Extract fragments from text files by line numbers, ranges, positions (line:column), or regex patterns.

EXAMPLES:
    sel 30-35 file.txt             Output lines 30-35
    sel 10,15-20,22 file.txt       Output lines 10, 15-20, and 22
    sel -L 3 42 file.txt           Show line 42 with 3 lines of context
    sel 23:260+100 file.txt        Show a 100-character window around line 23, column 260
    sel -L 2 23:260 file.txt       Show a positional line with surrounding lines
    sel -e ERROR log.txt           Search for 'ERROR' pattern
    sel -L 2 -e MARKER source.rs   Search with line context
    sel file.txt                   Output entire file with line numbers"
)]
pub struct Cli {
    /// Show N lines of context before and after matches
    #[arg(short = 'L', long = "line-context", value_name = "N")]
    pub line_context: Option<usize>,

    /// Diagnostic-only legacy flag. Do not use for behavior.
    #[arg(short = 'c', value_name = "N", hide = true)]
    pub legacy_c: Option<String>,

    /// Diagnostic-only sed-shaped flag. Do not use for behavior.
    #[arg(short = 'n', hide = true, action = clap::ArgAction::SetTrue)]
    pub legacy_n: bool,

    /// Diagnostic-only removed flag. Do not use for behavior.
    #[arg(long = "char-context", value_name = "N", hide = true)]
    pub legacy_char_context: Option<String>,

    /// Don't output line numbers
    ///
    /// Filenames are still shown when processing multiple files.
    #[arg(short = 'l', long = "no-line-numbers")]
    pub no_line_numbers: bool,

    /// Regular expression pattern (PCRE-like syntax)
    ///
    /// When using -e, the selector argument is ignored.
    /// Multiple files can be specified with -e.
    #[arg(short = 'e', long = "regex", value_name = "PATTERN")]
    pub regex: Option<String>,

    /// Always print filename prefix
    ///
    /// By default, filename is only shown when processing multiple files.
    #[arg(short = 'H', long = "with-filename")]
    pub with_filename: bool,

    /// Color output [auto, always, never]
    ///
    /// Default is 'auto' (enabled when stdout is a terminal).
    #[arg(long = "color", value_name = "WHEN")]
    pub color: Option<String>,

    /// Selector and/or file(s)
    ///
    /// The first positional argument can be:
    /// - A selector (line number, range, position) if it matches selector syntax
    /// - A filename otherwise
    ///
    /// When using -e, all positional arguments are treated as files.
    #[arg(value_name = "SELECTOR_OR_FILE")]
    pub args: Vec<String>,
}

impl Cli {
    /// Get the selector from arguments (only valid when not using -e).
    pub fn get_selector(&self) -> Option<String> {
        if self.regex.is_some() || self.args.is_empty() {
            return None;
        }

        match Self::classify_arg(&self.args[0]) {
            ArgShape::LineSelector | ArgShape::BarePosition | ArgShape::WindowedPosition => {
                Some(self.args[0].clone())
            }
            ArgShape::NotSelector => None,
        }
    }

    /// Get the list of input files.
    pub fn get_files(&self) -> Vec<PathBuf> {
        if self.args.is_empty() {
            return Vec::new();
        }

        if self.regex.is_some() {
            return self.args.iter().map(PathBuf::from).collect();
        }

        let start = if self.get_selector().is_some() { 1 } else { 0 };

        self.args[start..].iter().map(PathBuf::from).collect()
    }

    /// Classify an argument by whether it has a selector-like shape.
    pub fn classify_arg(s: &str) -> ArgShape {
        if s.is_empty() {
            return ArgShape::NotSelector;
        }

        if Self::is_line_selector_shape(s) {
            return ArgShape::LineSelector;
        }

        if Self::is_windowed_position_shape(s) {
            return ArgShape::WindowedPosition;
        }

        if Self::is_bare_position_shape(s) {
            return ArgShape::BarePosition;
        }

        ArgShape::NotSelector
    }

    fn is_line_selector_shape(s: &str) -> bool {
        s.split(',').all(|part| {
            if part.is_empty() {
                return false;
            }

            if let Some((start, end)) = part.split_once('-') {
                !start.is_empty()
                    && !end.is_empty()
                    && start.chars().all(|c| c.is_ascii_digit())
                    && end.chars().all(|c| c.is_ascii_digit())
            } else {
                part.chars().all(|c| c.is_ascii_digit())
            }
        })
    }

    fn is_bare_position_shape(s: &str) -> bool {
        s.split(',').all(Self::is_bare_position_part_shape)
    }

    fn is_windowed_position_shape(s: &str) -> bool {
        let mut has_windowed_part = false;

        let all_position_parts = s.split(',').all(|part| {
            if Self::is_windowed_position_part_shape(part) {
                has_windowed_part = true;
                true
            } else {
                Self::is_bare_position_part_shape(part)
            }
        });

        all_position_parts && has_windowed_part
    }

    fn is_bare_position_part_shape(part: &str) -> bool {
        let Some((line, column)) = part.split_once(':') else {
            return false;
        };

        !line.is_empty()
            && !column.is_empty()
            && line.chars().all(|c| c.is_ascii_digit())
            && column.chars().all(|c| c.is_ascii_digit())
    }

    fn is_windowed_position_part_shape(part: &str) -> bool {
        let Some((position, window)) = part.split_once('+') else {
            return false;
        };

        !window.is_empty()
            && window.chars().all(|c| c.is_ascii_digit())
            && Self::is_bare_position_part_shape(position)
    }

    fn has_bare_position_part(s: &str) -> bool {
        s.split(',').any(Self::is_bare_position_part_shape)
    }

    fn is_selector_like_arg(s: &str) -> bool {
        !s.is_empty()
            && s.chars().any(|c| c.is_ascii_digit())
            && s.chars()
                .all(|c| c.is_ascii_digit() || c == ',' || c == ':' || c == '-' || c == '+')
    }

    /// Validate CLI arguments and check for conflicts.
    pub fn validate(&self) -> crate::Result<()> {
        if self.legacy_n {
            return Err(crate::SelError::Message(
                "'-n' is sed syntax and is not supported by sel.\nUse 'sel 1,3 file.txt' to select individual lines, or 'sel 1-3 file.txt' to select a range.".to_string(),
            ));
        }

        if let Some(value) = &self.legacy_c {
            let suggestion = if value.parse::<usize>().is_ok() {
                format!("Use '-L {value}' or '--line-context {value}' for line context.")
            } else {
                "Use '-L N' or '--line-context N' for line context.".to_string()
            };

            return Err(crate::SelError::Message(format!(
                "'-c' is not supported by sel.\n{suggestion}"
            )));
        }

        if self.legacy_char_context.is_some() {
            return Err(crate::SelError::Message(
                "'--char-context' is not supported by sel.\nUse a positional selector with an embedded window, such as '20:32+100 file.txt'.".to_string(),
            ));
        }

        if self.args.is_empty() {
            return Err(crate::SelError::Message(
                "No input files specified".to_string(),
            ));
        }

        if self.regex.is_some() {
            for arg in &self.args {
                match Self::classify_arg(arg) {
                    ArgShape::BarePosition | ArgShape::WindowedPosition => {
                        return Err(crate::SelError::Message(
                            "regex mode uses line context only.\nUse '-L N -e PATTERN file.txt' for regex context.".to_string(),
                        ));
                    }
                    ArgShape::LineSelector | ArgShape::NotSelector => {}
                }
            }

            return Ok(());
        }

        let selector = self.get_selector();

        if selector.is_none() && Self::is_selector_like_arg(&self.args[0]) {
            return Err(crate::SelError::InvalidSelector(self.args[0].clone()));
        }

        if let Some(selector) = &selector
            && matches!(
                Self::classify_arg(selector),
                ArgShape::BarePosition | ArgShape::WindowedPosition
            )
            && Self::has_bare_position_part(selector)
            && self.line_context.is_none()
        {
            if selector.contains(',') {
                return Err(crate::SelError::Message(format!(
                    "Bare positional selectors require line context or embedded windows.\nUse '-L N {selector}' for line context, or add a window to each position such as '15:30+N,23:260+N'."
                )));
            }

            let Some((line, column)) = selector.split_once(':') else {
                unreachable!("bare position shape must contain ':'");
            };
            let replacement = format!("{line}-{column}");
            return Err(crate::SelError::Message(format!(
                "sel uses '-' for line ranges. Use '{replacement}' to select lines {line} through {column}.\nFor positional selectors, use '{selector}+N' for a character window or '-L N {selector}' for line context."
            )));
        }

        let file_start = usize::from(selector.is_some());
        let first_file = self
            .args
            .get(file_start)
            .map(String::as_str)
            .unwrap_or("<file>");
        if let Some(args_after_first_file) = self.args.get(file_start.saturating_add(1)..) {
            for arg in args_after_first_file {
                let misplaced_selector = matches!(
                    Self::classify_arg(arg),
                    ArgShape::LineSelector | ArgShape::BarePosition | ArgShape::WindowedPosition
                ) || Self::is_selector_like_arg(arg);

                if misplaced_selector {
                    return Err(crate::SelError::Message(format!(
                        "selector '{arg}' appears after file path '{first_file}'.\nPut the selector before file paths: sel {arg} {first_file}"
                    )));
                }
            }
        }

        if self.get_files().is_empty() {
            return Err(crate::SelError::Message(
                "No input files specified".to_string(),
            ));
        }

        Ok(())
    }

    /// Get the color mode based on the --color flag and terminal detection.
    pub fn color_mode(&self) -> ColorMode {
        match self.color.as_deref() {
            Some("always") => ColorMode::Always,
            Some("never") => ColorMode::Never,
            Some("auto") | None => {
                // Check if stdout is a terminal
                if std::io::stdout().is_terminal() {
                    ColorMode::Always
                } else {
                    ColorMode::Never
                }
            }
            Some(_) => ColorMode::Never, // Invalid value, default to never
        }
    }
}

/// Color output mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    /// Always colorize output.
    Always,
    /// Never colorize output.
    Never,
}

/// Positional argument shape for early CLI diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgShape {
    /// Not selector-shaped.
    NotSelector,
    /// Line selector such as `42`, `10-20`, or `1,5,10-15`.
    LineSelector,
    /// Bare positional selector such as `23:260`.
    BarePosition,
    /// Positional selector with a character window such as `23:260+100`.
    WindowedPosition,
}

impl ColorMode {
    /// Returns true if coloring should be applied.
    pub fn should_colorize(&self) -> bool {
        matches!(self, Self::Always)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_with_selector() {
        let cli = Cli::parse_from(["sel", "10-20", "file.txt"]);
        assert_eq!(cli.get_selector(), Some("10-20".to_string()));
        assert_eq!(cli.get_files().len(), 1);
        assert_eq!(cli.get_files()[0], PathBuf::from("file.txt"));
    }

    #[test]
    fn test_cli_without_selector() {
        let cli = Cli::parse_from(["sel", "file.txt"]);
        assert_eq!(cli.get_selector(), None);
        assert_eq!(cli.get_files().len(), 1);
        assert_eq!(cli.get_files()[0], PathBuf::from("file.txt"));
    }

    #[test]
    fn test_cli_with_context() {
        let cli = Cli::parse_from(["sel", "-L", "3", "42", "file.txt"]);
        assert_eq!(cli.line_context, Some(3));
        assert_eq!(cli.get_selector(), Some("42".to_string()));
        assert_eq!(cli.get_files().len(), 1);
    }

    #[test]
    fn test_cli_regex_mode() {
        let cli = Cli::parse_from(["sel", "-e", "ERROR", "log.txt"]);
        assert_eq!(cli.regex, Some("ERROR".to_string()));
        assert_eq!(cli.get_selector(), None);
        assert_eq!(cli.get_files().len(), 1);
        assert_eq!(cli.get_files()[0], PathBuf::from("log.txt"));
    }

    #[test]
    fn test_cli_regex_multiple_files() {
        let cli = Cli::parse_from(["sel", "-e", "ERROR", "log1.txt", "log2.txt"]);
        assert_eq!(cli.regex, Some("ERROR".to_string()));
        assert_eq!(cli.get_files().len(), 2);
    }

    #[test]
    fn test_classify_arg() {
        assert_eq!(Cli::classify_arg("42"), ArgShape::LineSelector);
        assert_eq!(Cli::classify_arg("10-20"), ArgShape::LineSelector);
        assert_eq!(Cli::classify_arg("1,5,10-15"), ArgShape::LineSelector);
        assert_eq!(Cli::classify_arg("23:260"), ArgShape::BarePosition);
        assert_eq!(Cli::classify_arg("15:30,23:260"), ArgShape::BarePosition);
        assert_eq!(Cli::classify_arg("23:260+100"), ArgShape::WindowedPosition);
        assert_eq!(
            Cli::classify_arg("15:30+20,23:260+100"),
            ArgShape::WindowedPosition
        );
        assert_eq!(Cli::classify_arg("2:5+10,2:8"), ArgShape::WindowedPosition);
        assert_eq!(Cli::classify_arg("file.txt"), ArgShape::NotSelector);
        assert_eq!(Cli::classify_arg(""), ArgShape::NotSelector);
        assert_eq!(Cli::classify_arg(":260"), ArgShape::NotSelector);
        assert_eq!(Cli::classify_arg("23:"), ArgShape::NotSelector);
    }

    #[test]
    fn test_invalid_selector_like_first_arg_is_invalid_selector() {
        for arg in ["1,23:260", "10-20-30", "1,,2"] {
            let cli = Cli::parse_from(["sel", arg, "file.txt"]);
            let err = cli.validate().unwrap_err().to_string();
            assert!(err.contains("Invalid selector"), "{err}");
            assert!(err.contains(arg), "{err}");
        }
    }

    #[test]
    fn test_invalid_selector_like_after_file_is_misplaced_selector() {
        let cli = Cli::parse_from(["sel", "file.txt", "1,,2"]);
        let err = cli.validate().unwrap_err().to_string();
        assert!(
            err.contains("selector '1,,2' appears after file path"),
            "{err}"
        );
        assert!(err.contains("sel 1,,2 file.txt"), "{err}");
    }

    #[test]
    fn test_comma_separated_bare_positions_use_generic_guidance() {
        let cli = Cli::parse_from(["sel", "15:30,23:260", "file.txt"]);
        let err = cli.validate().unwrap_err().to_string();
        assert!(
            err.contains("Bare positional selectors require line context"),
            "{err}"
        );
        assert!(err.contains("-L N 15:30,23:260"), "{err}");
        assert!(!err.contains("15-30"), "{err}");
    }

    #[test]
    fn test_mixed_position_list_with_line_context_validates() {
        let cli = Cli::parse_from(["sel", "-L", "1", "2:5+10,2:8", "file.txt"]);
        assert_eq!(cli.get_selector(), Some("2:5+10,2:8".to_string()));
        cli.validate().unwrap();
    }

    #[test]
    fn test_mixed_position_list_without_line_context_uses_bare_guidance() {
        let cli = Cli::parse_from(["sel", "2:5+10,2:8", "file.txt"]);
        let err = cli.validate().unwrap_err().to_string();
        assert!(
            err.contains("Bare positional selectors require line context"),
            "{err}"
        );
        assert!(err.contains("-L N 2:5+10,2:8"), "{err}");
        assert!(!err.contains("Invalid selector"), "{err}");
    }

    #[test]
    fn test_legacy_c_nonnumeric_uses_generic_line_context_hint() {
        let cli = Cli::parse_from(["sel", "-c", "file.txt"]);
        let err = cli.validate().unwrap_err().to_string();
        assert!(err.contains("'-c' is not supported"), "{err}");
        assert!(err.contains("-L N"), "{err}");
        assert!(err.contains("--line-context N"), "{err}");
        assert!(!err.contains("-L file.txt"), "{err}");
    }
}
