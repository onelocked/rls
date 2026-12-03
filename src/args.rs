use std::ffi::OsString;

pub struct Args {
    pub directories: Vec<String>,
    pub show_icons: bool,
    pub no_color: bool,
    pub show_hidden: bool,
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
    "      --show-hidden              Show dotfiles, symlink targets, user and group columns\n",
    "      --no-color                 Disable colored output\n",
    "      --icons                    Show icons\n",
    "      --no-icons                 Hide icons\n",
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
    pub fn parse() -> Self {
        match parse_from(std::env::args_os().skip(1)) {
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

fn parse_from<I: IntoIterator<Item = OsString>>(args: I) -> ParseOutcome {
    let mut directories = Vec::new();
    let mut positional_only = false;
    let mut no_color = false;
    let mut icons: Option<bool> = None;
    let mut show_hidden = false;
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
                "no-color" => no_color = true,
                "icons" => icons = Some(true),
                "no-icons" => icons = Some(false),
                "show-hidden" => show_hidden = true,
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
        show_icons: icons.unwrap_or_else(crate::utils::tty::stdout_is_terminal),
        no_color,
        show_hidden,
        sort_dirs_first: sort_dirs_first.unwrap_or(true),
        sort_case_sensitive: sort_case_sensitive.unwrap_or(true),
        sort_natural: sort_natural.unwrap_or(true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> ParseOutcome {
        parse_from(args.iter().map(OsString::from))
    }

    fn run(args: &[&str]) -> Args {
        match parse(args) {
            ParseOutcome::Run(args) => args,
            _ => panic!("expected arguments, got a different outcome"),
        }
    }

    #[test]
    fn defaults_to_current_directory() {
        let args = run(&[]);
        assert_eq!(args.directories, ["."]);
        assert!(!args.no_color);
        assert!(!args.show_hidden);
    }

    #[test]
    fn flag_pairs_are_last_wins() {
        assert!(!run(&["--icons", "--no-icons"]).show_icons);
        assert!(run(&["--no-icons", "--icons"]).show_icons);
        assert!(run(&["--no-sort-natural", "--sort-natural"]).sort_natural);
        assert!(!run(&["--sort-natural", "--no-sort-natural"]).sort_natural);
    }

    #[test]
    fn show_hidden_is_opt_in() {
        assert!(!run(&[]).show_hidden);
        assert!(run(&["--show-hidden"]).show_hidden);
    }

    #[test]
    fn clustered_short_flags_parse() {
        assert!(matches!(parse(&["-h"]), ParseOutcome::Help));
        assert!(matches!(parse(&["-V"]), ParseOutcome::Version));
        assert!(matches!(parse(&["-x"]), ParseOutcome::Unexpected(_)));
    }

    #[test]
    fn double_dash_stops_flag_parsing() {
        let args = run(&["--", "--icons", "-a"]);
        assert_eq!(args.directories, ["--icons", "-a"]);
        assert!(!args.show_hidden);
    }

    #[test]
    fn lone_dash_is_a_positional() {
        assert_eq!(run(&["-"]).directories, ["-"]);
    }
}
