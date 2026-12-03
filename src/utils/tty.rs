use std::io::IsTerminal;
use std::sync::LazyLock;

static STDOUT_IS_TERMINAL: LazyLock<bool> = LazyLock::new(|| std::io::stdout().is_terminal());

pub fn stdout_is_terminal() -> bool {
    *STDOUT_IS_TERMINAL
}
