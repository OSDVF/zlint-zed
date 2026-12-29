use std::env;
use zed_extension_api::{
    self as zed, Command, Extension, LanguageServerId, Result, Worktree, settings::LspSettings,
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

        let zlint_path = if let Some(ref binary) = settings.binary {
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

        let python_path = worktree
            .which("python3")
            .or_else(|| worktree.which("python"))
            .ok_or_else(|| {
                "Python 3 is required to run the ZLint language server wrapper.".to_string()
            })?;

        let script_path = env::current_dir()
            .map_err(|e| e.to_string())?
            .join("zlint-lsp.py")
            .to_string_lossy()
            .to_string();

        Ok(Command {
            command: python_path,
            args: vec![script_path, zlint_path],
            env: Default::default(),
        })
    }
}

zed::register_extension!(ZlintExtension);
