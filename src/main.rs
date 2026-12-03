mod args;
mod entry;
mod formatter;
mod lister;
mod listing;
mod sorter;
mod theme;
mod utils;

use args::Args;
use std::io::IsTerminal;

fn main() {
    match run() {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(error) => {
            eprintln!("rls: {}", error);
            std::process::exit(1);
        }
    }
}

fn restore_default_sigpipe() {
    // SAFETY: called before any threads are spawned; resetting SIGPIPE to its default has no other preconditions.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

fn run() -> std::io::Result<bool> {
    args::handle_early_flags();

    let args = Args::parse();

    let no_color = args.no_color || !std::io::stdout().is_terminal();
    theme::set_no_color(no_color);
    if no_color {
        colored::control::set_override(false);
    } else {
        utils::color::set_theme(theme::load_theme().unwrap_or_default());
    }
    restore_default_sigpipe();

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

        match listing::list_directory(directory, &args) {
            Ok(()) => printed_any = true,
            Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {
                return Err(error);
            }
            Err(error) => {
                eprintln!("rls: {}: {}", directory, error);
                all_ok = false;
            }
        }
    }

    Ok(all_ok)
}
