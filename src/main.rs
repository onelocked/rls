mod args;
mod color;
mod entry;
mod formatter;
mod git;
mod icons;
mod lister;
mod listing;
mod metadata;
mod sorter;
mod tty;

use args::Args;
use formatter::escape_display;
use std::borrow::Cow;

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
    let args = Args::parse();

    let no_color = args.no_color
        || (!args.force_colors
            && (std::env::var_os("NO_COLOR").is_some() || !tty::stdout_is_terminal()));
    color::set_no_color(no_color);
    restore_default_sigpipe();

    let multiple = args.directories.len() > 1;
    let mut all_ok = true;
    let mut printed_any = false;

    for directory in &args.directories {
        if !args.tree && multiple && std::path::Path::new(directory).is_dir() {
            use std::io::Write;
            let mut stdout = std::io::stdout().lock();
            if printed_any {
                writeln!(stdout)?;
            }
            writeln!(
                stdout,
                "{}:",
                escape_display(Cow::Borrowed(directory.as_str()))
            )?;
        }

        match listing::list_directory(directory, &args, args.tree && printed_any) {
            Ok(ok) => {
                printed_any = true;
                all_ok &= ok;
            }
            Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {
                return Err(error);
            }
            Err(error) => {
                let shown = escape_display(Cow::Borrowed(directory.as_str()));
                eprintln!("rls: {}: {}", shown, error);
                all_ok = false;
            }
        }
    }

    Ok(all_ok)
}
