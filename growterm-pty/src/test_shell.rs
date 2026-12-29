//! Shared by the tests that start a real shell.

use std::path::PathBuf;
use std::sync::Once;

/// An empty zsh configuration directory. The user's own startup files are slow
/// and have side effects: a shell killed while `pyenv init` runs leaves a lock
/// behind that holds up every new shell for a minute.
pub fn clean_zdotdir() -> PathBuf {
    let dir = std::env::temp_dir().join("growterm-test-shell");
    std::fs::create_dir_all(&dir).expect("create the test shell's directory");
    // Without a .zshrc, zsh starts its new-user questionnaire instead.
    std::fs::write(dir.join(".zshrc"), "").expect("write the test shell's .zshrc");
    dir
}

/// Make shells started by this test process use [`clean_zdotdir`].
/// Every test calls this before it spawns, so none starts a shell earlier.
pub fn use_clean_shell() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| std::env::set_var("ZDOTDIR", clean_zdotdir()));
}
