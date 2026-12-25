use std::ffi::OsString;

pub struct Args {
    pub directories: Vec<String>,
    pub show_icons: bool,
    pub show_git: bool,
    pub no_color: bool,
    pub force_colors: bool,
    pub show_hidden: bool,
    pub show_links: bool,
    pub sort_dirs_first: bool,
    pub sort_case_sensitive: bool,
    pub sort_natural: bool,
    pub tree: bool,
    pub tree_depth: Option<usize>,
}

pub enum ParseOutcome {
    Run(Args),
    Help,
    Version,
    Unexpected(String),
    InvalidValue(String),
}

const HELP: &str = concat!(
    "Usage: ",
    env!("CARGO_PKG_NAME"),
    " [OPTIONS] [PATH]...\n",
    "\n",
    "Arguments:\n",
    "  [PATH]...       The directories or files to list [default: .]\n",
    "\n",
    "Options:\n",
    "  -a, --show-hidden              Show dotfiles and user/group columns\n",
    "                                 (--tree shows only dotfiles)\n",
    "      --show-links               Show symlink targets\n",
    "      --no-color                 Disable colored output\n",
    "      --force-colors             Force colored output when not a terminal\n",
    "      --no-icons                 Hide icons\n",
    "      --git                      Show git status icons\n",
    "      --tree                     List directories recursively (names only)\n",
    "      --tree-depth <N>           Limit tree depth to N levels (implies --tree)\n",
    "      --no-sort-dirs-first       Do not group directories first\n",
    "      --no-sort-case-sensitive   Sort names case-insensitively\n",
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
            ParseOutcome::InvalidValue(message) => {
                eprintln!(
                    "error: {}\n\nTry 'rls --help' for more information.",
                    message
                );
                std::process::exit(2);
            }
        }
    }
}

fn parse_depth(value: &str) -> Result<usize, ParseOutcome> {
    match value.parse::<usize>() {
        Ok(depth) if depth > 0 => Ok(depth),
        _ => Err(ParseOutcome::InvalidValue(format!(
            "invalid value '{}' for '--tree-depth'",
            value
        ))),
    }
}

fn parse_from<I: IntoIterator<Item = OsString>>(args: I) -> ParseOutcome {
    let mut directories = Vec::new();
    let mut positional_only = false;
    let mut no_color = false;
    let mut force_colors = false;
    let mut show_icons = None;
    let mut show_git = false;
    let mut show_hidden = false;
    let mut show_links = false;
    let mut sort_dirs_first = true;
    let mut sort_case_sensitive = true;
    let mut sort_natural = true;
    let mut tree = false;
    let mut tree_depth = None;

    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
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
            if let Some(value) = long.strip_prefix("tree-depth=") {
                match parse_depth(value) {
                    Ok(depth) => {
                        tree = true;
                        tree_depth = Some(depth);
                    }
                    Err(outcome) => return outcome,
                }
                continue;
            }
            match long {
                "no-color" => no_color = true,
                "force-colors" => force_colors = true,
                "no-icons" => show_icons = Some(false),
                "git" => show_git = true,
                "show-hidden" => show_hidden = true,
                "show-links" => show_links = true,
                "no-sort-dirs-first" => sort_dirs_first = false,
                "no-sort-case-sensitive" => sort_case_sensitive = false,
                "no-sort-natural" => sort_natural = false,
                "tree" => tree = true,
                "tree-depth" => {
                    let Some(value) = args.next() else {
                        return ParseOutcome::InvalidValue(
                            "missing value for '--tree-depth'".to_string(),
                        );
                    };
                    match parse_depth(&value.to_string_lossy()) {
                        Ok(depth) => {
                            tree = true;
                            tree_depth = Some(depth);
                        }
                        Err(outcome) => return outcome,
                    }
                }
                "help" => return ParseOutcome::Help,
                "version" => return ParseOutcome::Version,
                _ => return ParseOutcome::Unexpected(text.to_string()),
            }
            continue;
        }
        for short in text[1..].chars() {
            match short {
                'a' => show_hidden = true,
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
        show_icons: show_icons.unwrap_or(force_colors || crate::tty::stdout_is_terminal()),
        show_git,
        no_color,
        force_colors,
        show_hidden,
        show_links,
        sort_dirs_first,
        sort_case_sensitive,
        sort_natural,
        tree,
        tree_depth,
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
        assert!(!args.show_git);
        assert!(!args.no_color);
        assert!(!args.force_colors);
        assert!(!args.show_hidden);
        assert!(!args.show_links);
        assert!(args.sort_dirs_first);
        assert!(args.sort_case_sensitive);
        assert!(args.sort_natural);
        assert!(!args.tree);
        assert_eq!(args.tree_depth, None);
    }

    #[test]
    fn tree_options_parse_and_depth_implies_tree() {
        let args = run(&["--tree"]);
        assert!(args.tree);
        assert_eq!(args.tree_depth, None);

        let args = run(&["--tree-depth", "2"]);
        assert!(args.tree);
        assert_eq!(args.tree_depth, Some(2));

        let args = run(&["--tree-depth=3"]);
        assert!(args.tree);
        assert_eq!(args.tree_depth, Some(3));

        assert!(matches!(
            parse(&["--tree-depth", "0"]),
            ParseOutcome::InvalidValue(_)
        ));
        assert!(matches!(
            parse(&["--tree-depth", "x"]),
            ParseOutcome::InvalidValue(_)
        ));
        assert!(matches!(
            parse(&["--tree-depth"]),
            ParseOutcome::InvalidValue(_)
        ));
    }

    #[test]
    fn negative_flags_disable_defaults() {
        assert!(!run(&["--no-sort-dirs-first"]).sort_dirs_first);
        assert!(!run(&["--no-sort-case-sensitive"]).sort_case_sensitive);
        assert!(!run(&["--no-sort-natural"]).sort_natural);
        assert!(!run(&["--no-icons"]).show_icons);
    }

    #[test]
    fn force_colors_enables_icons_unless_disabled() {
        let args = run(&["--force-colors"]);
        assert!(args.force_colors);
        assert!(args.show_icons || crate::tty::stdout_is_terminal());

        assert!(!run(&["--force-colors", "--no-icons"]).show_icons);
        assert!(!run(&["--no-icons", "--force-colors"]).show_icons);
    }

    #[test]
    fn git_is_opt_in() {
        assert!(!run(&[]).show_git);
        assert!(run(&["--git"]).show_git);
    }

    #[test]
    fn show_hidden_is_opt_in() {
        assert!(!run(&[]).show_hidden);
        assert!(run(&["--show-hidden"]).show_hidden);
        assert!(run(&["-a"]).show_hidden);
        assert!(!run(&["-a"]).show_links);
        assert!(run(&["--show-links"]).show_links);
        assert!(!run(&["--show-links"]).show_hidden);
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
