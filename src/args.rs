use crate::config::Config;
use std::ffi::OsString;
use std::io::IsTerminal;

pub struct Args {
    pub directories: Vec<String>,
    pub show_icons: bool,
    pub no_color: bool,
    pub no_dotfiles: bool,
    pub show_user_group: bool,
    pub sort_dirs_first: bool,
    pub sort_case_sensitive: bool,
    pub sort_natural: bool,
}

pub enum ParseOutcome {
    Run(Args),
    Help,
    Version,
    Unexpected(String),
}

const HELP: &str = concat!(
    "Usage: ",
    env!("CARGO_PKG_NAME"),
    " [OPTIONS] [DIRECTORY]...\n",
    "\n",
    "Arguments:\n",
    "  [DIRECTORY]...  The directories or files to list [default: .]\n",
    "\n",
    "Options:\n",
    "  -a, --all                      Show dotfiles\n",
    "  -A, --almost-all               Show dotfiles except . and ..\n",
    "      --no-color                 Disable colored output\n",
    "      --icons                    Show icons\n",
    "      --no-icons                 Hide icons\n",
    "      --no-dotfiles              Hide dotfiles\n",
    "      --user-group               Show user and group columns\n",
    "      --sort-dirs-first          List directories before files\n",
    "      --no-sort-dirs-first       Do not group directories first\n",
    "      --sort-case-sensitive      Sort names case-sensitively\n",
    "      --no-sort-case-sensitive   Sort names case-insensitively\n",
    "      --sort-natural             Sort numeric runs naturally\n",
    "      --no-sort-natural          Sort names byte-wise\n",
    "  -h, --help                     Print help\n",
    "  -V, --version                  Print version\n",
);

fn print_help() {
    print!("{}", HELP);
}

fn print_version() {
    println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
}

/// Handles `--help` and `--version` before config or theme files are touched.
pub fn handle_early_flags() {
    for arg in std::env::args_os().skip(1) {
        match arg.to_str() {
            Some("--") => break,
            Some("-h" | "--help") => {
                print_help();
                std::process::exit(0);
            }
            Some("-V" | "--version") => {
                print_version();
                std::process::exit(0);
            }
            _ => {}
        }
    }
}

impl Args {
    pub fn parse(config: &Config) -> Self {
        match parse_from(std::env::args_os().skip(1), config) {
            ParseOutcome::Run(args) => args,
            ParseOutcome::Help => {
                print_help();
                std::process::exit(0);
            }
            ParseOutcome::Version => {
                print_version();
                std::process::exit(0);
            }
            ParseOutcome::Unexpected(arg) => {
                eprintln!(
                    "error: unexpected argument '{}'\n\nTry 'rls --help' for more information.",
                    arg
                );
                std::process::exit(2);
            }
        }
    }
}

fn parse_from<I: IntoIterator<Item = OsString>>(args: I, config: &Config) -> ParseOutcome {
    let mut directories = Vec::new();
    let mut positional_only = false;
    let mut all = false;
    let mut almost_all = false;
    let mut no_color = false;
    let mut icons: Option<bool> = None;
    let mut no_dotfiles_flag = false;
    let mut show_user_group = false;
    let mut sort_dirs_first: Option<bool> = None;
    let mut sort_case_sensitive: Option<bool> = None;
    let mut sort_natural: Option<bool> = None;

    for arg in args {
        let text = arg.to_string_lossy();
        if positional_only || text == "-" || !text.starts_with('-') {
            directories.push(text.into_owned());
            continue;
        }
        if text == "--" {
            positional_only = true;
            continue;
        }
        if let Some(long) = text.strip_prefix("--") {
            match long {
                "all" => all = true,
                "almost-all" => almost_all = true,
                "no-color" => no_color = true,
                "icons" => icons = Some(true),
                "no-icons" => icons = Some(false),
                "no-dotfiles" => no_dotfiles_flag = true,
                "user-group" => show_user_group = true,
                "sort-dirs-first" => sort_dirs_first = Some(true),
                "no-sort-dirs-first" => sort_dirs_first = Some(false),
                "sort-case-sensitive" => sort_case_sensitive = Some(true),
                "no-sort-case-sensitive" => sort_case_sensitive = Some(false),
                "sort-natural" => sort_natural = Some(true),
                "no-sort-natural" => sort_natural = Some(false),
                "help" => return ParseOutcome::Help,
                "version" => return ParseOutcome::Version,
                _ => return ParseOutcome::Unexpected(text.to_string()),
            }
            continue;
        }
        for short in text[1..].chars() {
            match short {
                'a' => all = true,
                'A' => almost_all = true,
                'h' => return ParseOutcome::Help,
                'V' => return ParseOutcome::Version,
                _ => return ParseOutcome::Unexpected(text.to_string()),
            }
        }
    }

    if directories.is_empty() {
        directories.push(".".to_string());
    }

    ParseOutcome::Run(Args {
        directories,
        show_icons: icons.unwrap_or(config.show_icons && std::io::stdout().is_terminal()),
        no_color,
        no_dotfiles: (no_dotfiles_flag || config.filter.no_dotfiles) && !all && !almost_all,
        show_user_group,
        sort_dirs_first: sort_dirs_first.unwrap_or(config.sort.dirs_first),
        sort_case_sensitive: sort_case_sensitive.unwrap_or(config.sort.case_sensitive),
        sort_natural: sort_natural.unwrap_or(config.sort.natural),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str], config: &Config) -> ParseOutcome {
        parse_from(args.iter().map(OsString::from), config)
    }

    fn run(args: &[&str], config: &Config) -> Args {
        match parse(args, config) {
            ParseOutcome::Run(args) => args,
            _ => panic!("expected arguments, got a different outcome"),
        }
    }

    #[test]
    fn defaults_to_current_directory() {
        let args = run(&[], &Config::default());
        assert_eq!(args.directories, ["."]);
        assert!(!args.no_color);
        assert!(!args.no_dotfiles);
    }

    #[test]
    fn flag_pairs_are_last_wins() {
        let config = Config::default();
        assert!(!run(&["--icons", "--no-icons"], &config).show_icons);
        assert!(run(&["--no-icons", "--icons"], &config).show_icons);
        assert!(run(&["--no-sort-natural", "--sort-natural"], &config).sort_natural);
        assert!(!run(&["--sort-natural", "--no-sort-natural"], &config).sort_natural);
    }

    #[test]
    fn user_group_flag_is_opt_in() {
        let config = Config::default();
        assert!(!run(&[], &config).show_user_group);
        assert!(run(&["--user-group"], &config).show_user_group);
    }

    #[test]
    fn all_and_almost_all_disable_the_dotfile_filter() {
        let mut config = Config::default();
        config.filter.no_dotfiles = true;
        assert!(!run(&["-aA"], &config).no_dotfiles);
        assert!(!run(&["-a"], &config).no_dotfiles);
        assert!(!run(&["--almost-all"], &config).no_dotfiles);
    }

    #[test]
    fn clustered_short_flags_parse() {
        let mut config = Config::default();
        config.filter.no_dotfiles = true;
        assert!(!run(&["-aA"], &config).no_dotfiles);
        assert!(matches!(parse(&["-aAh"], &config), ParseOutcome::Help));
        assert!(matches!(parse(&["-ax"], &config), ParseOutcome::Unexpected(_)));
    }

    #[test]
    fn double_dash_stops_flag_parsing() {
        let args = run(&["--", "--icons", "-a"], &Config::default());
        assert_eq!(args.directories, ["--icons", "-a"]);
        assert!(!args.show_icons);
    }

    #[test]
    fn lone_dash_is_a_positional() {
        assert_eq!(run(&["-"], &Config::default()).directories, ["-"]);
    }
}
