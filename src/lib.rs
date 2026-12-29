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

        let lsp_binary = worktree
            .which("zlint-lsp")
            .unwrap_or_else(|| "zlint-lsp".to_string());

        Ok(Command {
            command: lsp_binary,
            args: vec![zlint_bin],
            env: Default::default(),
        })
    }
}

zed::register_extension!(ZlintExtension);
