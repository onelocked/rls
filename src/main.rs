mod args;
mod config;
mod entry;
mod error;
mod formatter;
mod lister;
mod listing;
mod sorter;
mod theme;
mod utils;

use args::Args;
use error::{RlsError, Result};
use std::io::IsTerminal;

fn main() {
    match run() {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        // A reader such as `head` closed the pipe; that is not an error.
        Err(RlsError::Io(error)) if error.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(error) => {
            eprintln!("rls: {}", error);
            std::process::exit(1);
        }
    }
}

/// Lets listings die quietly on a closed pipe, like `ls`, instead of
/// panicking inside `println!`.
fn restore_default_sigpipe() {
    // SAFETY: called before any threads are spawned; resetting a signal
    // disposition to its default has no other preconditions.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

fn run() -> Result<bool> {
    args::handle_early_flags();

    let (config, config_error) = config::Config::load();
    let args = Args::parse(&config);

    let no_color =
        args.no_color || config.theme == "none" || !std::io::stdout().is_terminal();
    theme::set_no_color(no_color);
    if no_color {
        // Keep `colored` from emitting escapes for borders/headers on a TTY.
        colored::control::set_override(false);
    } else {
        utils::color::set_theme(config.get_theme());
    }
    restore_default_sigpipe();

    if let Some(error) = config_error {
        eprintln!("Warning: {}", error);
    }

    let multiple = args.directories.len() > 1;
    let mut all_ok = true;
    let mut printed_any = false;

    for directory in &args.directories {
        if multiple && std::path::Path::new(directory).is_dir() {
            use std::io::Write;
            let mut stdout = std::io::stdout().lock();
            if printed_any {
                writeln!(stdout)?;
            }
            writeln!(stdout, "{}:", directory)?;
        }

        match listing::list_directory(directory, &args, &config) {
            Ok(()) => printed_any = true,
            Err(RlsError::Io(error)) if error.kind() == std::io::ErrorKind::BrokenPipe => {
                return Err(RlsError::Io(error));
            }
            Err(error) => {
                eprintln!("rls: {}: {}", directory, error);
                all_ok = false;
            }
        }
    }

    Ok(all_ok)
}
