//! Starts `cspell-rs lsp` in Zed.
use zed_extension_api as zed;

struct CspellRs;

impl zed::Extension for CspellRs {
    fn new() -> Self {
        CspellRs
    }

    fn language_server_command(&mut self, _: &zed::LanguageServerId, worktree: &zed::Worktree) -> zed::Result<zed::Command> {
        let command = worktree.which("cspell-rs").ok_or("cspell-rs is not in PATH, see https://github.com/tranhuuhuy297/cspell-rs#install")?;
        Ok(zed::Command { command, args: vec!["lsp".into()], env: worktree.shell_env() })
    }
}

zed::register_extension!(CspellRs);
