use std::env;
use zed_extension_api::{
    self as zed, Command, Extension, LanguageServerId, Result, Worktree, node_binary_path,
    settings::LspSettings,
};

struct ZlintExtension {}

impl Extension for ZlintExtension {
    fn new() -> Self {
        Self {}
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree)?;

        let zlint_bin = if let Some(ref binary) = settings.binary {
            if let Some(ref path) = binary.path {
                path.clone()
            } else {
                worktree
                    .which("zlint")
                    .unwrap_or_else(|| "zlint".to_string())
            }
        } else {
            worktree
                .which("zlint")
                .unwrap_or_else(|| "zlint".to_string())
        };

        let node_path = node_binary_path()?;
        let script_path = env::current_dir()
            .map_err(|e| e.to_string())?
            .join("zlint-lsp.js")
            .to_string_lossy()
            .to_string();

        Ok(Command {
            command: node_path,
            args: vec![script_path, zlint_bin],
            env: Default::default(),
        })
    }
}

zed::register_extension!(ZlintExtension);
